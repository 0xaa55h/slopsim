using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Map;

/// <summary>
/// Puts the map's tunnels into the network and draws them the way they are built today: a concrete
/// tube with a wide arch over both tracks, cut off slantwise where it comes out of a round hill.
/// </summary>
public partial class TunnelView : Node3D
{
    // The arch inside: half its width, where it begins to bend, and its height in the middle.
    private const float HalfWidth = 5.8f;
    private const float Spring = 3.4f;
    private const float Height = 9.5f;
    private const float Lining = 0.75f;
    // Metres that the top of the opening lies behind its foot.
    private const float Slant = 6f;
    // Metres to where it is too dark to see.
    private const float Depth = 14f;

    private const float HillHeight = 14f;
    // It rises over these metres behind the opening, and falls to both sides from this far from the middle.
    private const float HillRise = 17f;
    private const float HillTop = 2f;
    private const int HillRows = 14;
    private const int HillColumns = 9;
    private const int ArchPieces = 24;

    private static readonly Color Concrete = new(0.72f, 0.72f, 0.70f);
    private static readonly Color Rim = new(0.82f, 0.82f, 0.80f);
    private static readonly Color Black = new(0.015f, 0.015f, 0.02f);

    [Export] public Terrain Terrain { get; set; } = null!;
    [Export] public TrackView Tracks { get; set; } = null!;
    [Export] public TrackPanel Panel { get; set; } = null!;
    [Export] public CameraRig Camera { get; set; } = null!;
    [Export] public Texture2D GrassTexture { get; set; } = null!;

    public IReadOnlyList<Tunnel> Tunnels { get; private set; } = [];

    private int _next;

    public override void _Ready()
    {
        Tunnels = MapTunnels.Generate(Terrain.Seed);
        var grass = new StandardMaterial3D
        {
            AlbedoTexture = GrassTexture,
            AlbedoColor = Terrain.GrassTint,
            TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
            Uv1Scale = Vector3.One * 0.25f,
            Roughness = 1f,
            CullMode = BaseMaterial3D.CullModeEnum.Disabled,
        };
        foreach (var tunnel in Tunnels)
        {
            Tracks.Network.AddObstacle(tunnel.Hill());
            foreach (var track in tunnel.Tracks())
                Tracks.Network.AddFixed(track, default);
            // Everything is measured from the opening's foot: X to the right, Z back into the hill.
            var root = new Node3D
            {
                Name = "Tunnel", Transform = TrackMesher.Place(new TrackCurve(tunnel.Portal, tunnel.Heading, 0f, 0f), 0f),
            };
            root.AddChild(new MeshInstance3D { Name = "Hill", Mesh = BuildHill(), MaterialOverride = grass });
            root.AddChild(new MeshInstance3D { Name = "Tube", Mesh = BuildTube() });
            AddChild(root);
        }
        Panel.TunnelPicked += ShowNext;
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (@event is InputEventKey { Pressed: true, Keycode: Key.H } key && !key.IsEcho())
            ShowNext();
    }

    private void ShowNext()
    {
        Camera.JumpTo(TrackMesher.ToWorld(Tunnels[_next].Portal));
        _next = (_next + 1) % Tunnels.Count;
    }

    /// <summary>The arch from its left foot over the top to its right foot.</summary>
    /// <param name="beyond">Metres outside of the lining's inner side.</param>
    private static List<Vector2> Arch(float beyond)
    {
        float half = HalfWidth + beyond, rise = Height + beyond - Spring;
        var points = new List<Vector2> { new(-half, 0f), new(-half, Spring / 2f) };
        for (int i = 0; i <= ArchPieces; i++)
        {
            float angle = Mathf.Pi * i / ArchPieces;
            points.Add(new Vector2(-Mathf.Cos(angle) * half, Spring + Mathf.Sin(angle) * rise));
        }
        points.AddRange([new(half, Spring / 2f), new(half, 0f)]);
        return points;
    }

    /// <summary>Metres behind the opening's foot to where the tube is cut off at a height.</summary>
    private static float CutAt(float height) => Slant * Mathf.Pow(Mathf.Clamp(height / (Height + Lining), 0f, 1f), 1.3f);

    private static float HillAt(float x, float behind) => HillHeight * Bulge(behind / HillRise)
        * (1f - Bulge((Mathf.Abs(x) - HillTop) / (Tunnel.HillHalfWidth - HillTop)));

    private static float Bulge(float part) => Mathf.SmoothStep(0f, 1f, Mathf.Clamp(part, 0f, 1f));

    private static ArrayMesh BuildTube()
    {
        var parts = new ModelBuilder();
        var (inner, outer) = (Arch(0f), Arch(Lining));
        float[] rows = [0f, 0.12f, 0.27f, 0.45f, 0.7f, 1f];
        for (int i = 0; i + 1 < inner.Count; i++)
        {
            var (a, b) = (inner[i], inner[i + 1]);
            var (c, d) = (outer[i], outer[i + 1]);
            var outward = new Vector3(c.X + d.X, c.Y + d.Y - Spring, 0f);
            Vector3 Cut(Vector2 point) => new(point.X, point.Y, CutAt(point.Y));
            parts.Face(Cut(a), Cut(b), Cut(d), Cut(c), Vector3.Forward, Rim);
            // The outside goes on below the hill.
            parts.Face(Cut(c), Cut(d), new Vector3(d.X, d.Y, HillRise), new Vector3(c.X, c.Y, HillRise), outward, Concrete);
            // Inside it gets darker, whatever the sun does.
            for (int j = 0; j + 1 < rows.Length; j++)
            {
                Vector3 In(Vector2 point, float part) => new(point.X, point.Y, Mathf.Lerp(CutAt(point.Y), Depth, part));
                parts.Face(In(a, rows[j]), In(b, rows[j]), In(b, rows[j + 1]), In(a, rows[j + 1]), -outward, Shade(Concrete.Darkened(0.25f), (rows[j] + rows[j + 1]) / 2f), true);
            }
        }
        // Joints of its concrete rings.
        for (float along = 2.5f; along < HillRise; along += 2.5f)
            for (int i = 0; i + 1 < outer.Count; i++)
                if (CutAt(outer[i].Y) < along && CutAt(outer[i + 1].Y) < along)
                    parts.Bar(new Vector3(outer[i].X, outer[i].Y, along), new Vector3(outer[i + 1].X, outer[i + 1].Y, along), 0.05f, Concrete.Darkened(0.25f));
        for (int j = 0; j + 1 < rows.Length; j++)
        {
            float from = rows[j] * Depth, to = rows[j + 1] * Depth;
            parts.Face(new Vector3(-HalfWidth, 0.04f, from), new Vector3(HalfWidth, 0.04f, from), new Vector3(HalfWidth, 0.04f, to), new Vector3(-HalfWidth, 0.04f, to),
                Vector3.Up, Shade(Concrete.Darkened(0.45f), (rows[j] + rows[j + 1]) / 2f), true);
            // A walkway with a handrail along both walls.
            foreach (int side in new[] { -1, 1 })
            {
                float wall = side * HalfWidth, edge = side * (HalfWidth - 0.9f);
                var color = Shade(Concrete, (rows[j] + rows[j + 1]) / 2f);
                parts.Face(new Vector3(wall, 0.55f, from), new Vector3(edge, 0.55f, from), new Vector3(edge, 0.55f, to), new Vector3(wall, 0.55f, to), Vector3.Up, color, true);
                parts.Face(new Vector3(edge, 0f, from), new Vector3(edge, 0.55f, from), new Vector3(edge, 0.55f, to), new Vector3(edge, 0f, to), Vector3.Left * side, color.Darkened(0.2f), true);
            }
        }
        // Lamps on both walls.
        for (float along = 4.5f; along < Depth - 1f; along += 3f)
            foreach (int side in new[] { -1, 1 })
            {
                float x = side * (HalfWidth - 0.06f);
                parts.Face(new Vector3(x, 3.0f, along - 0.4f), new Vector3(x, 3.0f, along + 0.4f), new Vector3(x, 3.16f, along + 0.4f), new Vector3(x, 3.16f, along - 0.4f),
                    Vector3.Left * side, Shade(new Color(1f, 0.95f, 0.8f), along / Depth * 0.35f), true);
            }
        parts.Face(new Vector3(-HalfWidth, 0f, Depth), new Vector3(HalfWidth, 0f, Depth), new Vector3(HalfWidth, Height, Depth), new Vector3(-HalfWidth, Height, Depth),
            Vector3.Forward, Black, true);
        // A low kerb leads the ground up to the tube.
        foreach (int side in new[] { -1, 1 })
            parts.Slab(new Transform3D(Basis.Identity, new Vector3(side * (HalfWidth + Lining + 0.35f), 0f, 0f)),
                ModelBuilder.Rounded(0.2f, new Vector2(0f, 0.3f), new Vector2(0.7f, 0.6f)), 0f, HillRise / 2f, Concrete);
        return parts.Build();
    }

    private static Color Shade(Color color, float part) => color.Lerp(Black, 1f - Mathf.Pow(1f - Mathf.Clamp(part, 0f, 1f), 1.6f));

    /// <summary>
    /// The hill in columns from its front to the map's edge. Those over the tube begin where the
    /// tube comes out of the slope.
    /// </summary>
    private static ArrayMesh BuildHill()
    {
        const float half = HalfWidth + Lining;
        var arch = Arch(Lining);
        var columns = new List<List<Vector3>>();
        void Column(float x, float behind, float height)
        {
            var column = new List<Vector3> { new(x, height, behind) };
            for (int i = 1; i <= HillRows; i++)
            {
                // Closer together where it is steep.
                float at = Mathf.Lerp(behind, Tunnel.HillLength, Mathf.Pow(i / (float)HillRows, 1.6f));
                column.Add(new Vector3(x, HillAt(x, at), at));
            }
            columns.Add(column);
        }
        for (int i = HillColumns; i > 0; i--)
            Column(-Mathf.Lerp(half, Tunnel.HillHalfWidth, i / (float)HillColumns), 0f, 0f);
        foreach (var point in arch)
            Column(point.X, SlopeAt(point), point.Y);
        for (int i = 1; i <= HillColumns; i++)
            Column(Mathf.Lerp(half, Tunnel.HillHalfWidth, i / (float)HillColumns), 0f, 0f);

        var surface = new SurfaceTool();
        surface.Begin(Mesh.PrimitiveType.Triangles);
        // Where the map ends it is cut straight.
        surface.SetSmoothGroup(uint.MaxValue);
        foreach (var (left, right) in columns.Zip(columns.Skip(1)))
            foreach (var corner in new[] { left[^1], right[^1] with { Y = 0f }, right[^1], left[^1], left[^1] with { Y = 0f }, right[^1] with { Y = 0f } })
            {
                surface.SetUV(new Vector2(corner.X, corner.Y));
                surface.AddVertex(corner);
            }
        surface.SetSmoothGroup(0);
        foreach (var (left, right) in columns.Zip(columns.Skip(1)))
            for (int i = 0; i < HillRows; i++)
                foreach (var corner in new[] { left[i], right[i + 1], right[i], left[i], left[i + 1], right[i + 1] })
                {
                    surface.SetUV(new Vector2(corner.X, corner.Z));
                    surface.AddVertex(corner);
                }
        surface.GenerateNormals();
        return surface.Commit();
    }

    /// <summary>Metres behind the opening to where the hill is as high as a point of the tube.</summary>
    private static float SlopeAt(Vector2 point)
    {
        float low = 0f, high = HillRise;
        for (int i = 0; i < 24; i++)
        {
            float middle = (low + high) / 2f;
            if (HillAt(point.X, middle) < point.Y)
                low = middle;
            else
                high = middle;
        }
        return high;
    }
}
