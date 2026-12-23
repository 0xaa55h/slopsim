using System.Collections.Generic;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Map;

/// <summary>Puts the map's tunnels into the network and draws their portals and hills.</summary>
public partial class TunnelView : Node3D
{
    private const float HillHeight = 10.5f;
    private const float WallHalfWidth = 8f;
    private const float WallHeight = 10f;
    private const float OpeningHeight = 8.2f;
    private const float OpeningHalfWidth = 2.1f;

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
        var concrete = new StandardMaterial3D { AlbedoColor = new Color(0.62f, 0.61f, 0.58f), Roughness = 1f };
        var dark = new StandardMaterial3D
        {
            AlbedoColor = new Color(0.02f, 0.02f, 0.03f), ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
        };
        foreach (var tunnel in Tunnels)
        {
            Tracks.Network.AddObstacle(tunnel.Hill());
            foreach (var track in tunnel.Tracks())
                Tracks.Network.AddFixed(track, default);
            AddChild(BuildPortal(tunnel, grass, concrete, dark));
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

    private static Node3D BuildPortal(Tunnel tunnel, Material grass, Material concrete, Material dark)
    {
        // The hill is swept in world space, everything else is placed at the portal.
        var root = new Node3D { Name = "Tunnel" };
        var back = tunnel.Portal - TrackCurve.Direction(tunnel.Heading) * Tunnel.HillLength;
        Vector2[] outline =
        [
            new(-Tunnel.HillHalfWidth, 0f), new(-WallHalfWidth - 1f, HillHeight),
            new(WallHalfWidth + 1f, HillHeight), new(Tunnel.HillHalfWidth, 0f),
        ];
        root.AddChild(new MeshInstance3D
        {
            Mesh = TrackMesher.Sweep(new TrackCurve(back, tunnel.Heading, Tunnel.HillLength, 0f), grass, outline),
        });

        var portal = new Node3D
        {
            Transform = TrackMesher.Place(new TrackCurve(tunnel.Portal, tunnel.Heading, 0f, 0f), 0f),
        };
        root.AddChild(portal);
        void Box(float left, float right, float bottom, float top, float depth, float forward, Material material) =>
            portal.AddChild(new MeshInstance3D
            {
                Mesh = new BoxMesh { Size = new Vector3(right - left, top - bottom, depth) },
                Position = new Vector3((left + right) / 2f, (bottom + top) / 2f, -forward),
                MaterialOverride = material,
            });

        const float centre = Tunnel.TrackSpacing / 2f;
        const float outer = centre + OpeningHalfWidth;
        const float inner = centre - OpeningHalfWidth;
        Box(-WallHalfWidth, -outer, 0f, WallHeight, 1.4f, 0f, concrete);
        Box(outer, WallHalfWidth, 0f, WallHeight, 1.4f, 0f, concrete);
        Box(-inner, inner, 0f, OpeningHeight, 1.4f, 0f, concrete);
        Box(-outer, outer, OpeningHeight, WallHeight, 1.4f, 0f, concrete);
        Box(-WallHalfWidth - 0.4f, WallHalfWidth + 0.4f, WallHeight, WallHeight + 0.6f, 2f, 0.1f, concrete);
        Box(-outer, outer, 0f, OpeningHeight, 0.1f, -0.6f, dark);
        foreach (int side in new[] { -1, 1 })
            portal.AddChild(Slope(side, grass));
        return root;
    }

    /// <summary>Closes the front of the hill beside the wall.</summary>
    private static MeshInstance3D Slope(int side, Material material)
    {
        Vector2[] corners =
        [
            new(WallHalfWidth, 0f), new(WallHalfWidth, HillHeight),
            new(WallHalfWidth + 1f, HillHeight), new(Tunnel.HillHalfWidth, 0f),
        ];
        var surface = new SurfaceTool();
        surface.Begin(Mesh.PrimitiveType.Triangles);
        foreach (int i in side > 0 ? new[] { 0, 1, 2, 0, 2, 3 } : [0, 2, 1, 0, 3, 2])
        {
            surface.SetNormal(new Vector3(0f, 0f, -1f));
            surface.SetUV(corners[i] / 4f);
            surface.AddVertex(new Vector3(corners[i].X * side, corners[i].Y, 0f));
        }
        return new MeshInstance3D { Mesh = surface.Commit(), MaterialOverride = material };
    }
}
