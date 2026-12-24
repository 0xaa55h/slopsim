using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>Tests of what vehicles look like.</summary>
internal static class VehicleModelTests
{
    // Square metres that are seen to flicker.
    private const float Noticed = 0.01f;

    private readonly record struct Triangle(Vector3 A, Vector3 B, Vector3 C, Vector3 Normal, Color Color)
    {
        public Aabb Box => new Aabb(A, Vector3.Zero).Expand(B).Expand(C);
    }

    public static void Run(Action<bool, string> check)
    {
        foreach (var type in VehicleType.Every)
        {
            var model = type.CreateModel();
            var body = model.FindChildren("*", "MeshInstance3D", true, false).OfType<MeshInstance3D>().First(m => m.GetParent() != model);
            var flickers = Flickering(TrianglesOf(body.Mesh));
            check(flickers.Count == 0, $"no two faces of {type.Name} fight for one place{string.Concat(flickers.Take(4).Select(f => $"; {f.Area:0.00} m2 at {f.Place.Snapped(0.01f)}, {f.Colors}"))}");
            model.Free();
        }
    }

    private static List<Triangle> TrianglesOf(Mesh mesh)
    {
        var triangles = new List<Triangle>();
        for (int s = 0; s < mesh.GetSurfaceCount(); s++)
        {
            var arrays = mesh.SurfaceGetArrays(s);
            var vertices = arrays[(int)Mesh.ArrayType.Vertex].AsVector3Array();
            var normals = arrays[(int)Mesh.ArrayType.Normal].AsVector3Array();
            var colors = arrays[(int)Mesh.ArrayType.Color].AsColorArray();
            var indices = arrays[(int)Mesh.ArrayType.Index].AsInt32Array();
            int count = indices.Length > 0 ? indices.Length : vertices.Length;
            int At(int i) => indices.Length > 0 ? indices[i] : i;
            for (int i = 0; i + 2 < count; i += 3)
            {
                var (a, b, c) = (vertices[At(i)], vertices[At(i + 1)], vertices[At(i + 2)]);
                if ((b - a).Cross(c - a).Length() > 0.002f)
                    triangles.Add(new Triangle(a, b, c, normals[At(i)], colors[At(i)]));
            }
        }
        return triangles;
    }

    /// <summary>Faces of different colours that lie in one plane, one over the other, with nothing before them.</summary>
    private static List<(float Area, Vector3 Place, string Colors)> Flickering(List<Triangle> triangles)
    {
        const float same = 0.0008f;
        var found = new List<(float, Vector3, string)>();
        foreach (var facing in triangles.GroupBy(t => (t.Normal * 100f).Round()))
        {
            var normal = facing.First().Normal;
            // The camera is never below.
            if (normal.Y < -0.5f)
                continue;
            var across = normal.Cross(Mathf.Abs(normal.Y) < 0.9f ? Vector3.Up : Vector3.Right).Normalized();
            var up = normal.Cross(across);
            Vector2[] Flat(Triangle t) => [.. new[] { t.A, t.B, t.C }.Select(p => new Vector2(p.Dot(across), p.Dot(up)))];
            var sorted = facing.OrderBy(t => t.A.Dot(normal)).ToList();
            for (int i = 0; i < sorted.Count; i++)
                for (int k = i + 1; k < sorted.Count && sorted[k].A.Dot(normal) - sorted[i].A.Dot(normal) < same; k++)
                {
                    if (sorted[i].Color.IsEqualApprox(sorted[k].Color) || !sorted[i].Box.Grow(0.001f).Intersects(sorted[k].Box.Grow(0.001f)))
                        continue;
                    foreach (var part in Geometry2D.IntersectPolygons(Flat(sorted[i]), Flat(sorted[k])))
                    {
                        float area = Mathf.Abs(Enumerable.Range(0, part.Length).Sum(n => part[n].Cross(part[(n + 1) % part.Length]))) / 2f;
                        var middle = part.Aggregate(Vector2.Zero, (sum, p) => sum + p) / part.Length;
                        var place = across * middle.X + up * middle.Y + normal * sorted[i].A.Dot(normal);
                        if (area > Noticed && !IsCovered(triangles, place, normal))
                            found.Add((area, place, $"{sorted[i].Color.ToHtml(false)}/{sorted[k].Color.ToHtml(false)}"));
                    }
                }
        }
        return found.OrderByDescending(f => f.Item1).ToList();
    }

    /// <summary>Whether something is before a place, so that it is never seen: a panel on it, or the other wall from inside.</summary>
    private static bool IsCovered(List<Triangle> triangles, Vector3 place, Vector3 normal) =>
        triangles.Any(t => Mathf.Abs(t.Normal.Dot(normal)) > 0.3f
            && Geometry3D.SegmentIntersectsTriangle(place + normal * 0.003f, place + normal * 30f, t.A, t.B, t.C).VariantType != Variant.Type.Nil);
}
