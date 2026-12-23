using System;
using System.Collections.Generic;
using Godot;

namespace Slopsim.Tracks;

/// <summary>Builds meshes that follow a track curve.</summary>
public static class TrackMesher
{
    private const float MaxStep = 3f;
    // Straight track needs no more pieces for its shape, but textures jitter on very long triangles.
    private const float MaxStraightStep = 20f;
    private const float TextureMetres = 4f;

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
    /// listed left to right over the top.
    /// </summary>
    public static ArrayMesh Sweep(TrackCurve curve, Material material, params Vector2[][] outlines)
    {
        int steps = Mathf.Max(1, Mathf.CeilToInt(curve.Length / (curve.IsStraight ? MaxStraightStep : MaxStep)));
        var vertices = new List<Vector3>();
        var normals = new List<Vector3>();
        var uvs = new List<Vector2>();
        var indices = new List<int>();

        foreach (var outline in outlines)
        {
            for (int edge = 0; edge + 1 < outline.Length; edge++)
            {
                var left = outline[edge];
                var right = outline[edge + 1];
                var across = (right - left).Normalized();
                int first = vertices.Count;
                for (int i = 0; i <= steps; i++)
                {
                    var frame = Place(curve, curve.Length * i / steps);
                    var normal = frame.Basis * new Vector3(-across.Y, across.X, 0f);
                    foreach (var corner in new[] { left, right })
                    {
                        var vertex = frame * new Vector3(corner.X, corner.Y, 0f);
                        vertices.Add(vertex);
                        normals.Add(normal);
                        // World-aligned, so overlapping beds at switches look like one.
                        uvs.Add(new Vector2(vertex.X, vertex.Z) / TextureMetres);
                    }
                }
                for (int i = 0; i < steps; i++)
                {
                    int at = first + i * 2;
                    indices.AddRange([at, at + 2, at + 3, at, at + 3, at + 1]);
                }
            }
        }

        var arrays = new Godot.Collections.Array();
        arrays.Resize((int)Mesh.ArrayType.Max);
        arrays[(int)Mesh.ArrayType.Vertex] = vertices.ToArray();
        arrays[(int)Mesh.ArrayType.Normal] = normals.ToArray();
        arrays[(int)Mesh.ArrayType.TexUV] = uvs.ToArray();
        arrays[(int)Mesh.ArrayType.Index] = indices.ToArray();
        var mesh = new ArrayMesh();
        mesh.AddSurfaceFromArrays(Mesh.PrimitiveType.Triangles, arrays);
        mesh.SurfaceSetMaterial(0, material);
        return mesh;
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
