using System;
using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Tracks;

/// <summary>Builds meshes that follow a track curve.</summary>
public static class TrackMesher
{
    private const float MaxStep = 3f;
    // Straight track needs no more pieces for its shape, but textures jitter on very long triangles.
    private const float MaxStraightStep = 20f;

    public static Vector3 ToWorld(Vector2 ground, float height = 0f) => new(ground.X, height, ground.Y);

    /// <summary>Local X points right of the track, local -Z along it.</summary>
    public static Transform3D Place(TrackCurve curve, float along, float right = 0f, float height = 0f)
    {
        float heading = curve.HeadingAt(along);
        var side = TrackCurve.RightOf(heading);
        var basis = new Basis(ToWorld(side), Vector3.Up, -ToWorld(TrackCurve.Direction(heading)));
        return new Transform3D(basis, ToWorld(curve.PointAt(along) + side * right, height));
    }

    /// <summary>
    /// Sweeps cross-section outlines along the curve. Outline points are (metres right, height),
    /// listed left to right over the top. Texture coordinates are metres.
    /// </summary>
    public static ArrayMesh Sweep(TrackCurve curve, Material material, params Vector2[][] outlines) => Sweep([curve], material, outlines);

    /// <summary>The same along many curves in one mesh, as each mesh costs the processor time in every frame.</summary>
    public static ArrayMesh Sweep(IEnumerable<TrackCurve> curves, Material material, params Vector2[][] outlines) => Sweep(curves, material, null, outlines);

    /// <summary>The same with faces at both ends of every curve. Outlines have to be symmetrical.</summary>
    /// <param name="endSlope">Metres over which the ends run out to the ground, or 0 if they are upright.</param>
    public static ArrayMesh SweepClosed(IEnumerable<TrackCurve> curves, Material material, float endSlope, params Vector2[][] outlines) =>
        Sweep(curves, material, endSlope, outlines);

    private static ArrayMesh Sweep(IEnumerable<TrackCurve> curves, Material material, float? endSlope, Vector2[][] outlines)
    {
        var vertices = new List<Vector3>();
        var normals = new List<Vector3>();
        var uvs = new List<Vector2>();
        var indices = new List<int>();
        foreach (var curve in curves)
            Add(curve);

        var arrays = new Godot.Collections.Array();
        arrays.Resize((int)Mesh.ArrayType.Max);
        arrays[(int)Mesh.ArrayType.Vertex] = vertices.ToArray();
        arrays[(int)Mesh.ArrayType.Normal] = normals.ToArray();
        // The way the texture's width runs, for materials with a map of normals.
        arrays[(int)Mesh.ArrayType.Tangent] = Enumerable.Range(0, vertices.Count * 4).Select(i => i % 4 is 0 or 3 ? 1f : 0f).ToArray();
        arrays[(int)Mesh.ArrayType.TexUV] = uvs.ToArray();
        arrays[(int)Mesh.ArrayType.Index] = indices.ToArray();
        var mesh = new ArrayMesh();
        mesh.AddSurfaceFromArrays(Mesh.PrimitiveType.Triangles, arrays);
        mesh.SurfaceSetMaterial(0, material);
        return mesh;

        void Add(TrackCurve curve)
        {
            int steps = Mathf.Max(1, Mathf.CeilToInt(curve.Length / (curve.IsStraight ? MaxStraightStep : MaxStep)));
            var frames = Enumerable.Range(0, steps + 1).Select(i => Place(curve, curve.Length * i / steps)).ToArray();

            foreach (var outline in outlines)
            {
                for (int edge = 0; edge + 1 < outline.Length; edge++)
                {
                    var left = outline[edge];
                    var right = outline[edge + 1];
                    var across = (right - left).Normalized();
                    int first = vertices.Count;
                    foreach (var frame in frames)
                    {
                        var normal = frame.Basis * new Vector3(-across.Y, across.X, 0f);
                        foreach (var corner in new[] { left, right })
                        {
                            var vertex = frame * new Vector3(corner.X, corner.Y, 0f);
                            vertices.Add(vertex);
                            normals.Add(normal);
                            // World-aligned, so overlapping beds at switches look like one.
                            uvs.Add(new Vector2(vertex.X, vertex.Z));
                        }
                    }
                    for (int i = 0; i < steps; i++)
                    {
                        int at = first + i * 2;
                        indices.AddRange([at, at + 2, at + 3, at, at + 3, at + 1]);
                    }
                }
                if (endSlope is { } slope)
                {
                    Close(outline, frames[^1], slope);
                    Close(outline, frames[0].RotatedLocal(Vector3.Up, Mathf.Pi), slope);
                }
            }
        }

        void Close(Vector2[] outline, Transform3D frame, float slope)
        {
            float foot = outline[0].Y;
            // On a slope the outline's top reaches out to the ground while its foot stays.
            Vector3 Out(Vector2 point) => frame * new Vector3(point.X, foot, -slope);
            Vector3 On(Vector2 point) => frame * new Vector3(point.X, point.Y, 0f);
            if (slope > 0f)
            {
                for (int i = 0; i + 1 < outline.Length; i++)
                {
                    var (left, right) = (outline[i], outline[i + 1]);
                    if (left.Y > foot && right.Y > foot)
                        Fan(On(left), On(right), Out(right), Out(left));
                    else if (left.Y > foot)
                        Fan(On(left), On(right), Out(left));
                    else
                        Fan(On(left), On(right), Out(right));
                }
                return;
            }
            // Bands between the left and the right half.
            for (int i = 0; i < outline.Length / 2 - 1; i++)
                Fan(On(outline[i + 1]), On(outline[^(i + 2)]), On(outline[^(i + 1)]), On(outline[i]));
        }

        // Corners run anticlockwise, seen from outside.
        void Fan(params Vector3[] corners)
        {
            var normal = (corners[1] - corners[0]).Cross(corners[2] - corners[0]).Normalized();
            int first = vertices.Count;
            foreach (var corner in corners)
            {
                vertices.Add(corner);
                normals.Add(normal);
                // Upright faces would only show one line of a texture seen from above.
                uvs.Add(normal.Y > 0.1f ? new Vector2(corner.X, corner.Z) : new Vector2(corner.X + corner.Z, corner.Y));
            }
            for (int i = 1; i + 1 < corners.Length; i++)
                indices.AddRange([first, first + i + 1, first + i]);
        }
    }

    public static Vector2[] Box(float centre, float width, float bottom, float top) =>
    [
        new(centre - width / 2f, bottom), new(centre - width / 2f, top),
        new(centre + width / 2f, top), new(centre + width / 2f, bottom),
    ];

    public static MultiMeshInstance3D Repeat(Vector3 size, Material material, IReadOnlyList<Transform3D> places) =>
        Repeat(new BoxMesh { Size = size, Material = material }, places);

    public static MultiMeshInstance3D Repeat(Mesh mesh, IReadOnlyList<Transform3D> places)
    {
        var multi = new MultiMesh
        {
            TransformFormat = MultiMesh.TransformFormatEnum.Transform3D,
            Mesh = mesh,
            InstanceCount = places.Count,
        };
        for (int i = 0; i < places.Count; i++)
            multi.SetInstanceTransform(i, places[i]);
        return new MultiMeshInstance3D { Multimesh = multi };
    }

    /// <summary>Evenly spaced distances along a length, half a gap in from both ends.</summary>
    public static IEnumerable<float> Spread(float length, float spacing)
    {
        int count = Math.Max(1, Mathf.RoundToInt(length / spacing));
        for (int i = 0; i < count; i++)
            yield return length * (i + 0.5f) / count;
    }
}
