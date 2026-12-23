using System.Collections.Generic;
using Godot;

namespace Slopsim.Stations;

/// <summary>Collects long textured strips, one surface for each material.</summary>
public sealed class LongMesh
{
    private readonly Dictionary<Material, (List<Vector3> Vertices, List<Vector3> Normals, List<Vector2> Uvs)> _surfaces = new();

    /// <summary>A four-sided face in order around its edge, seen from the outward side.</summary>
    public void Face(Material material, Vector3 a, Vector3 b, Vector3 c, Vector3 d, Vector2 uvA, Vector2 uvC, Vector3 outward)
    {
        if (!_surfaces.TryGetValue(material, out var surface))
            _surfaces[material] = surface = ([], [], []);
        var normal = (c - a).Cross(d - b).Normalized();
        Vector2 uvB = new(uvC.X, uvA.Y), uvD = new(uvA.X, uvC.Y);
        if (normal.Dot(outward) < 0f)
            (b, d, uvB, uvD, normal) = (d, b, uvD, uvB, -normal);
        // Godot's front faces run clockwise.
        foreach (var (corner, uv) in new[] { (a, uvA), (c, uvC), (b, uvB), (a, uvA), (d, uvD), (c, uvC) })
        {
            surface.Vertices.Add(corner);
            surface.Normals.Add(normal);
            surface.Uvs.Add(uv);
        }
    }

    public ArrayMesh Build()
    {
        var mesh = new ArrayMesh();
        foreach (var (material, (vertices, normals, uvs)) in _surfaces)
        {
            var arrays = new Godot.Collections.Array();
            arrays.Resize((int)Mesh.ArrayType.Max);
            arrays[(int)Mesh.ArrayType.Vertex] = vertices.ToArray();
            arrays[(int)Mesh.ArrayType.Normal] = normals.ToArray();
            arrays[(int)Mesh.ArrayType.TexUV] = uvs.ToArray();
            mesh.AddSurfaceFromArrays(Mesh.PrimitiveType.Triangles, arrays);
            mesh.SurfaceSetMaterial(mesh.GetSurfaceCount() - 1, material);
        }
        return mesh;
    }
}
