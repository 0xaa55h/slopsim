using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using static Slopsim.Tracks.TrackMesher;

namespace Slopsim.Tracks;

/// <summary>
/// Builds what track looks like: bed, rails, sleepers with their fastenings and balises.
/// The textures are made by tools/draw_track_textures.py.
/// </summary>
public static class TrackModel
{
    private const float BedTop = 0.3f;
    private const float RailBottom = 0.36f;
    private const float RailCentre = 0.75f;
    private const float SleeperBottom = 0.20f;
    private const float SleeperSpacing = 0.65f;
    // How far the ballast runs out beyond the end of a segment. Where track goes on it is under the next bed.
    private const float EndSlope = 0.7f;
    // Metres up to which sleepers can be told from the ballast in a film.
    private const float SleepersSeen = 280f;

    private static readonly Vector2[] Ballast = [new(-2.3f, 0f), new(-1.6f, BedTop), new(1.6f, BedTop), new(2.3f, 0f)];
    private static readonly Vector2[] Slab = Box(0f, 3f, 0f, BedTop + 0.01f);

    private static readonly StandardMaterial3D BallastPaint = Textured("ballast", 2.2f, normals: true);
    private static readonly StandardMaterial3D SlabPaint = Textured("concrete", 4f);
    private static readonly StandardMaterial3D RustPaint = Textured("rust", 0.6f);
    // Where the wheels run. Not truly metallic, as the view from above has no sky to mirror.
    private static readonly StandardMaterial3D RunningPaint = new() { AlbedoColor = new Color(0.60f, 0.61f, 0.62f), Roughness = 0.35f };
    private static readonly StandardMaterial3D BalisePaint = new() { AlbedoColor = new Color(0.95f, 0.78f, 0.10f), Roughness = 1f };

    // Pale sleepers lighten the track also from where single ones cannot be told apart.
    private static readonly StandardMaterial3D FarSleepersPaint = new() { AlbedoColor = new Color("75706a"), Roughness = 1f };
    private static readonly Vector2[] FarSleepers = [new(-1.3f, BedTop + 0.02f), new(1.3f, BedTop + 0.02f)];

    private static readonly Mesh Balise = new BoxMesh { Size = new Vector3(0.5f, 0.1f, 0.7f), Material = BalisePaint };
    private static readonly Mesh ConcreteSleeper = BuildConcreteSleeper();
    private static readonly Mesh WoodenSleeper = BuildWoodenSleeper();

    public static Node3D Build(IReadOnlyList<TrackSegment> segments)
    {
        var model = new Node3D { Name = "Track" };
        void Add(Func<IReadOnlyList<TrackCurve>, Mesh> sweep, Func<TrackEquipment, bool>? which = null)
        {
            var curves = segments.Where(s => which == null || which(s.Equipment)).Select(s => s.Curve).ToList();
            if (curves.Count > 0)
                model.AddChild(Detail.Shadowless(new MeshInstance3D { Mesh = sweep(curves) }));
        }
        void AddRows(Mesh mesh, Func<TrackEquipment, bool> which, Func<TrackCurve, IEnumerable<float>> alongs, float height)
        {
            var places = segments.Where(s => which(s.Equipment))
                .Select(s => (s.Curve, alongs(s.Curve).Select(at => (at, Place(s.Curve, at, height: height))))).ToList();
            foreach (var row in Detail.Rows(places))
                model.AddChild(Detail.Shadowless(Detail.Within(Repeat(mesh, row), SleepersSeen)));
        }

        Add(curves => SweepClosed(curves, BallastPaint, EndSlope, Ballast), e => e.Bed == TrackBed.Ballast);
        Add(curves => SweepClosed(curves, SlabPaint, 0f, Slab), e => e.Bed != TrackBed.Ballast);
        Add(curves => SweepClosed(curves, RustPaint, 0f, RailSides(-RailCentre), RailSides(RailCentre)));
        Add(curves => Sweep(curves, RunningPaint, RailHead(-RailCentre), RailHead(RailCentre)));

        AddRows(WoodenSleeper, e => e.Sleepers == Sleepers.Wood, curve => Spread(curve.Length, SleeperSpacing), 0f);
        AddRows(ConcreteSleeper, e => e.Sleepers != Sleepers.Wood, curve => Spread(curve.Length, SleeperSpacing), 0f);
        var pale = segments.Where(s => s.Equipment.Sleepers != Sleepers.Wood).Select(s => s.Curve).ToList();
        if (pale.Count > 0)
            model.AddChild(Detail.Shadowless(Detail.Beyond(new MeshInstance3D { Mesh = Sweep(pale, FarSleepersPaint, FarSleepers) }, SleepersSeen)));
        // Pairs, so a train can tell which way it is going.
        AddRows(Balise, e => e.Etcs, curve => Spread(curve.Length, 100f)
            .SelectMany(at => new[] { at - 1.5f, at + 1.5f }).Where(at => at > 0f && at < curve.Length), 0.41f);
        return model;
    }

    /// <summary>A flat-bottomed rail from its foot up over the web and head. The very top is covered by <see cref="RailHead"/>.</summary>
    private static Vector2[] RailSides(float centre)
    {
        var right = new Vector2[]
        {
            new(0.036f, TrackView.RailTop - 0.002f), new(0.036f, 0.485f), new(0.012f, 0.470f), new(0.012f, 0.390f), new(0.075f, 0.374f), new(0.075f, RailBottom),
        };
        return right.Reverse().Select(p => new Vector2(-p.X, p.Y)).Concat(right).Select(p => p + new Vector2(centre, 0f)).ToArray();
    }

    private static Vector2[] RailHead(float centre) =>
        [new(centre - 0.036f, TrackView.RailTop - 0.004f), new(centre - 0.026f, TrackView.RailTop),
            new(centre + 0.026f, TrackView.RailTop), new(centre + 0.036f, TrackView.RailTop - 0.004f)];

    /// <summary>High under the rails and lower between them, as cast ones are, with a clip on either side of each rail.</summary>
    private static ArrayMesh BuildConcreteSleeper()
    {
        var mesh = new BlockMesh();
        var concrete = Textured("concrete", 1.3f);
        foreach (int side in new[] { -1, 1 })
        {
            mesh.Add(concrete, new(side * 0.79f, 0f), new(1.02f, 0.30f), new(0.98f, 0.22f), SleeperBottom, RailBottom);
            foreach (int edge in new[] { -1, 1 })
            {
                float at = side * RailCentre + edge * 0.105f;
                mesh.Add(RustPaint, new(at, 0f), new(0.085f, 0.13f), new(0.055f, 0.10f), RailBottom, RailBottom + 0.035f);
            }
        }
        mesh.Add(concrete, Vector2.Zero, new(0.62f, 0.24f), new(0.62f, 0.18f), SleeperBottom, RailBottom - 0.025f);
        return mesh.Build();
    }

    /// <summary>A beam with steel plates under the rails, each held by two bolts.</summary>
    private static ArrayMesh BuildWoodenSleeper()
    {
        var mesh = new BlockMesh();
        mesh.Add(Textured("sleeper_wood", 1.3f, 4f), Vector2.Zero, new(2.6f, 0.26f), new(2.58f, 0.235f), SleeperBottom, RailBottom - 0.012f);
        foreach (int side in new[] { -1, 1 })
        {
            mesh.Add(RustPaint, new(side * RailCentre, 0f), new(0.36f, 0.17f), new(0.35f, 0.16f), RailBottom - 0.014f, RailBottom + 0.003f);
            foreach (int edge in new[] { -1, 1 })
                mesh.Add(RustPaint, new(side * RailCentre + edge * 0.105f, 0f), new(0.055f, 0.09f), new(0.035f, 0.05f), RailBottom, RailBottom + 0.05f);
        }
        return mesh.Build();
    }

    /// <param name="metres">Covered by the picture's width.</param>
    /// <param name="shape">How many times wider than high the picture is.</param>
    private static StandardMaterial3D Textured(string name, float metres, float shape = 1f, bool normals = false)
    {
        var material = new StandardMaterial3D
        {
            AlbedoTexture = GD.Load<Texture2D>($"res://textures/{name}.png"), Uv1Scale = new Vector3(1f, shape, 1f) / metres, Roughness = 1f,
            TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
        };
        if (normals)
            (material.NormalEnabled, material.NormalTexture) = (true, GD.Load<Texture2D>($"res://textures/{name}_normal.png"));
        return material;
    }

    /// <summary>Blocks that narrow towards the top, without the face they stand on. Their texture coordinates are metres.</summary>
    private sealed class BlockMesh
    {
        private readonly Dictionary<Material, (List<Vector3> Vertices, List<Vector3> Normals, List<Vector2> Uvs)> _surfaces = new();

        public void Add(Material material, Vector2 centre, Vector2 bottomSize, Vector2 topSize, float bottom, float top)
        {
            if (!_surfaces.TryGetValue(material, out var surface))
                _surfaces[material] = surface = ([], [], []);
            Vector3 Corner(Vector2 size, float height, int x, int z) => new(centre.X + x * size.X / 2f, height, centre.Y + z * size.Y / 2f);
            void Face(Vector3 a, Vector3 b, Vector3 c, Vector3 d)
            {
                var normal = (c - a).Cross(b - a).Normalized();
                bool isEnd = Mathf.Abs(normal.X) > 0.7f;
                foreach (var corner in new[] { a, b, c, a, c, d })
                {
                    surface.Vertices.Add(corner);
                    surface.Normals.Add(normal);
                    surface.Uvs.Add(isEnd ? new Vector2(corner.Y, corner.Z) : new Vector2(corner.X, corner.Z + corner.Y));
                }
            }
            Face(Corner(topSize, top, -1, -1), Corner(topSize, top, 1, -1), Corner(topSize, top, 1, 1), Corner(topSize, top, -1, 1));
            foreach (var (x1, z1, x2, z2) in new[] { (-1, 1, 1, 1), (1, 1, 1, -1), (1, -1, -1, -1), (-1, -1, -1, 1) })
                Face(Corner(topSize, top, x1, z1), Corner(topSize, top, x2, z2), Corner(bottomSize, bottom, x2, z2), Corner(bottomSize, bottom, x1, z1));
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
}
