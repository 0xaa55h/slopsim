using System;
using System.Collections.Generic;
using Godot;

namespace Slopsim;

/// <summary>
/// Collects flat-coloured shapes into one mesh, so a whole vehicle or signal takes a few draw calls.
/// Points are (metres right, metres up, metres forward).
/// </summary>
public sealed class ModelBuilder
{
    private sealed class Surface
    {
        public readonly List<Vector3> Vertices = [];
        public readonly List<Vector3> Normals = [];
        public readonly List<Color> Colors = [];
    }

    private static readonly StandardMaterial3D Painted = new() { VertexColorUseAsAlbedo = true, VertexColorIsSrgb = true, Roughness = 0.8f };
    private static readonly StandardMaterial3D Glowing = new()
    {
        VertexColorUseAsAlbedo = true, VertexColorIsSrgb = true, ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
    };

    private readonly Surface _painted = new();
    private readonly Surface _glowing = new();

    /// <summary>A side of a vehicle as someone standing beside it sees it: X to their right, Y up and Z towards them.</summary>
    public static Transform3D SideWall(int side, float halfWidth) =>
        new(new Basis(At(0f, 0f, side), Vector3.Up, At(side, 0f, 0f)), At(side * halfWidth, 0f, 0f));

    /// <summary>The same for the front (1) or rear (-1) end.</summary>
    public static Transform3D EndWall(int end, float halfLength) =>
        new(new Basis(At(-end, 0f, 0f), Vector3.Up, At(0f, 0f, end)), At(0f, 0f, end * halfLength));

    /// <summary>Godot looks along -Z.</summary>
    public static Vector3 At(float right, float up, float forward) => new(right, up, -forward);

    /// <summary>A flat four-sided face, given in order around its edge, seen from the outward side.</summary>
    public void Face(Vector3 a, Vector3 b, Vector3 c, Vector3 d, Vector3 outward, Color color, bool glows = false)
    {
        var normal = (c - a).Cross(d - b).Normalized();
        if (normal.Dot(outward) < 0f)
            (b, d, normal) = (d, b, -normal);
        var surface = glows ? _glowing : _painted;
        // Godot's front faces run clockwise.
        ReadOnlySpan<Vector3> corners = [a, c, b, a, d, c];
        // With two corners in one place it is a triangle.
        foreach (var corner in corners[(a == b || b == c ? 3 : 0)..(c == d || d == a ? 3 : 6)])
        {
            surface.Vertices.Add(corner);
            surface.Normals.Add(normal);
            surface.Colors.Add(color);
        }
    }

    public void Box(Vector3 centre, Vector3 size, Color color) =>
        Box(new Transform3D(Basis.Identity, centre), size, color);

    public void Box(Transform3D place, Vector3 size, Color color)
    {
        var half = size / 2f;
        for (int axis = 0; axis < 3; axis++)
        {
            foreach (int side in new[] { -1, 1 })
            {
                Vector3 Corner(int u, int v)
                {
                    var corner = Vector3.Zero;
                    corner[axis] = side * half[axis];
                    corner[(axis + 1) % 3] = u * half[(axis + 1) % 3];
                    corner[(axis + 2) % 3] = v * half[(axis + 2) % 3];
                    return place * corner;
                }
                var outward = Vector3.Zero;
                outward[axis] = side;
                Face(Corner(-1, -1), Corner(1, -1), Corner(1, 1), Corner(-1, 1), place.Basis * outward, color);
            }
        }
    }

    /// <summary>A square bar between two points.</summary>
    public void Bar(Vector3 from, Vector3 to, float thickness, Color color)
    {
        var along = (to - from).Normalized();
        var side = along.Cross(Mathf.Abs(along.Y) > 0.9f ? Vector3.Right : Vector3.Up).Normalized();
        var basis = new Basis(side, along.Cross(side), along);
        if (basis.Determinant() < 0f)
            basis.X = -basis.X;
        Box(new Transform3D(basis, (from + to) / 2f), new Vector3(thickness, thickness, from.DistanceTo(to)), color);
    }

    public void Cylinder(Vector3 from, Vector3 to, float radius, Color color, int sides = 12, Color? end = null, bool endGlows = false)
    {
        var along = (to - from).Normalized();
        var u = along.Cross(Mathf.Abs(along.Y) > 0.9f ? Vector3.Right : Vector3.Up).Normalized();
        var v = along.Cross(u);
        Vector3 Rim(int i) => (u * Mathf.Cos(Mathf.Tau * i / sides) + v * Mathf.Sin(Mathf.Tau * i / sides)) * radius;
        for (int i = 0; i < sides; i++)
        {
            Face(from + Rim(i), from + Rim(i + 1), to + Rim(i + 1), to + Rim(i), Rim(i) + Rim(i + 1), color);
            if (i % 2 != 0)
                continue;
            // Two rim pieces and the centre make one face of each end.
            Face(from, from + Rim(i), from + Rim(i + 1), from + Rim(i + 2), -along, color);
            Face(to, to + Rim(i), to + Rim(i + 1), to + Rim(i + 2), along, end ?? color, endGlows);
        }
    }

    /// <summary>The outline of a convex shape with its corners rounded, always with an even number of points.</summary>
    public static Vector2[] Rounded(float radius, params Vector2[] corners)
    {
        const int pieces = 5;
        var outline = new List<Vector2>();
        for (int i = 0; i < corners.Length; i++)
        {
            var corner = corners[i];
            var back = (corners[(i + corners.Length - 1) % corners.Length] - corner).Normalized();
            var on = (corners[(i + 1) % corners.Length] - corner).Normalized();
            float half = Mathf.Abs(back.AngleTo(on)) / 2f;
            var centre = corner + (back + on).Normalized() * radius / Mathf.Sin(half);
            var from = corner + back * radius / Mathf.Tan(half) - centre;
            float turn = from.AngleTo(corner + on * radius / Mathf.Tan(half) - centre);
            for (int j = 0; j <= pieces; j++)
                outline.Add(centre + from.Rotated(turn * j / pieces));
        }
        return outline.ToArray();
    }

    /// <summary>A rounded upright rectangle around a point.</summary>
    public static Vector2[] Rounded(float radius, Vector2 centre, Vector2 size)
    {
        var half = size / 2f;
        return Rounded(radius, centre - half, centre + new Vector2(half.X, -half.Y), centre + half, centre + new Vector2(-half.X, half.Y));
    }

    /// <summary>An upright slab between two depths. The outline is (x, y) with an even number of points.</summary>
    public void Slab(Vector2[] outline, float back, float front, Color color) => Slab(Transform3D.Identity, outline, back, front, color);

    /// <param name="hasBack">False leaves it open, so that it can only be seen from the front.</param>
    public void Slab(Transform3D place, Vector2[] outline, float back, float front, Color color, bool hasBack = true)
    {
        var middle = Vector2.Zero;
        foreach (var point in outline)
            middle += point / outline.Length;
        Vector3 Place(Vector2 point, float depth) => place * new Vector3(point.X, point.Y, depth);
        Vector2 Point(int i) => outline[i % outline.Length];
        for (int i = 0; i < outline.Length; i++)
        {
            var across = Point(i) + Point(i + 1) - 2f * middle;
            var outward = place.Basis * new Vector3(across.X, across.Y, 0f);
            Face(Place(Point(i), back), Place(Point(i + 1), back), Place(Point(i + 1), front), Place(Point(i), front), outward, color);
            if (i % 2 != 0)
                continue;
            foreach (var (depth, way) in new[] { (back, Vector3.Forward), (front, Vector3.Back) })
                if (hasBack || depth == front)
                    Face(Place(middle, depth), Place(Point(i), depth), Place(Point(i + 1), depth), Place(Point(i + 2), depth), place.Basis * way, color);
        }
    }

    public ArrayMesh Build()
    {
        var mesh = new ArrayMesh();
        foreach (var (surface, material) in new[] { (_painted, Painted), (_glowing, Glowing) })
        {
            if (surface.Vertices.Count == 0)
                continue;
            var arrays = new Godot.Collections.Array();
            arrays.Resize((int)Mesh.ArrayType.Max);
            arrays[(int)Mesh.ArrayType.Vertex] = surface.Vertices.ToArray();
            arrays[(int)Mesh.ArrayType.Normal] = surface.Normals.ToArray();
            arrays[(int)Mesh.ArrayType.Color] = surface.Colors.ToArray();
            mesh.AddSurfaceFromArrays(Mesh.PrimitiveType.Triangles, arrays);
            mesh.SurfaceSetMaterial(mesh.GetSurfaceCount() - 1, material);
        }
        return mesh;
    }
}
