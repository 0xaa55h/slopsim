using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Signals;

/// <summary>Draws the signs for electric locomotives. Local -Z is the direction of trains, so they face +Z.</summary>
public partial class ElectricSignView : Node3D
{
    // Half of a diagonal. Two signs fit between the wires.
    private const float Half = 0.28f;
    private const float Spacing = 0.6f;
    private const float Middle = (TrackView.WireHeight + OverheadModel.CarrierHeight) / 2f + 0.03f;
    private const float PickPixels = 14f;

    private static readonly Color White = new(0.96f, 0.96f, 0.95f);
    private static readonly Color Blue = new(0.10f, 0.45f, 0.82f);
    private static readonly Color Grey = new(0.52f, 0.56f, 0.59f);

    private static readonly Dictionary<ElectricSignKind, Mesh> Boards = new();
    private static readonly Mesh Rod = new BoxMesh
    {
        Size = new Vector3(0.025f, 1f, 0.025f), Material = new StandardMaterial3D { AlbedoColor = Grey, Roughness = 1f },
    };

    private readonly TrackView _tracks;
    private readonly Interlocking _interlocking;
    private readonly Dictionary<ElectricSign, Node3D> _models = new();

    public IEnumerable<ElectricSign> Signs => _models.Keys;

    public ElectricSignView(TrackView tracks, Interlocking interlocking)
    {
        (_tracks, _interlocking, Name) = (tracks, interlocking, "ElectricSigns");
        tracks.Network.Changed += Refresh;
    }

    // Godot needs one to restore scripts; this is only made in code.
    private ElectricSignView() => (_tracks, _interlocking) = (null!, null!);

    /// <summary>The middle of a sign's board.</summary>
    public Vector3 PlaceOf(ElectricSign sign) => _models[sign].GlobalPosition;

    /// <summary>The sign seen at a place on the screen, if any.</summary>
    public ElectricSign? FindUnder(Vector2 mouse, Camera3D camera)
    {
        ElectricSign? best = null;
        float nearest = float.PositiveInfinity;
        foreach (var (sign, model) in _models)
        {
            var middle = model.GlobalPosition;
            if (camera.IsPositionBehind(middle))
                continue;
            var seen = camera.UnprojectPosition(middle);
            float distance = seen.DistanceTo(mouse);
            float reach = Mathf.Max(PickPixels, camera.UnprojectPosition(middle + camera.GlobalBasis.X * Half).DistanceTo(seen));
            if (distance > reach || distance >= nearest)
                continue;
            (best, nearest) = (sign, distance);
        }
        return best;
    }

    private void Refresh()
    {
        var signs = ElectricSigns.Plan(_interlocking, _tracks.Overheads).ToHashSet();
        foreach (var (sign, model) in _models.ToList())
        {
            if (signs.Contains(sign))
                continue;
            model.QueueFree();
            _models.Remove(sign);
        }
        foreach (var sign in signs)
            if (!_models.ContainsKey(sign))
                AddChild(_models[sign] = Create(sign));
    }

    /// <summary>A board between the two wires, on a rod from the upper one. More than two are made smaller to fit.</summary>
    private static Node3D Create(ElectricSign sign)
    {
        float size = Mathf.Min(1f, 2f / sign.Slots);
        float height = Middle + ((sign.Slots - 1) / 2f - sign.Slot) * Spacing * size;
        float rod = (OverheadModel.CarrierHeight - height) / size;
        var model = new MeshInstance3D
        {
            Mesh = BoardOf(sign.Kind),
            Transform = TrackMesher.Place(new TrackCurve(sign.OnTrack, sign.Heading, 0f, 0f), 0f, 0f, height).ScaledLocal(Vector3.One * size),
        };
        model.AddChild(new MeshInstance3D { Mesh = Rod, Position = new Vector3(0f, rod / 2f, -0.035f), Scale = new Vector3(1f, rod, 1f) });
        return model;
    }

    private static Mesh BoardOf(ElectricSignKind kind)
    {
        if (Boards.TryGetValue(kind, out var known))
            return known;
        var b = new ModelBuilder();
        // Shapes are given in halves of the diagonal, from the middle.
        void Diamond(float half, float front, Color color, float round = 0f)
        {
            float size = half * Half;
            Vector2[] corners = [new(0f, -size), new(size, 0f), new(0f, size), new(-size, 0f)];
            b.Slab(round > 0f ? ModelBuilder.Rounded(round, corners) : corners, 0f, front, color);
        }
        void Stroke(params Vector2[] points)
        {
            const float width = 0.17f;
            for (int i = 0; i + 1 < points.Length; i++)
            {
                var (from, to) = (points[i] * Half, points[i + 1] * Half);
                var side = (to - from).Normalized().Orthogonal() * width * Half / 2f;
                b.Slab([from - side, to - side, to + side, from + side], 0f, 0.03f, White);
            }
        }
        // Two sides of a square standing on its corner, that point this way.
        void Angle(Vector2 way)
        {
            var side = way.Orthogonal() * 0.5f;
            Stroke(way * 0.08f - side, way * 0.58f, way * 0.08f + side);
            Diamond(0.12f, 0.03f, White);
        }

        b.Slab(ModelBuilder.Rounded(0.024f, new Vector2(0f, -Half), new Vector2(Half, 0f), new Vector2(0f, Half), new Vector2(-Half, 0f)), -0.02f, 0f, Grey);
        Diamond(1f, 0.01f, White, 0.02f);
        Diamond(0.86f, 0.02f, Blue, 0.012f);
        switch (kind)
        {
            case ElectricSignKind.PrepareToLower:
                Stroke(new(-0.5f, -0.19f), new(-0.04f, -0.19f));
                Stroke(new(0.04f, 0.19f), new(0.5f, 0.19f));
                break;
            case ElectricSignKind.Lower:
                Stroke(new(-0.62f, 0f), new(0.62f, 0f));
                break;
            case ElectricSignKind.Raise:
                Stroke(new(0f, -0.62f), new(0f, 0.62f));
                break;
            case ElectricSignKind.StartOfDc:
                Stroke(new(-0.36f, 0.16f), new(0.36f, 0.16f));
                Stroke(new(-0.36f, -0.16f), new(0.36f, -0.16f));
                break;
            case ElectricSignKind.StartOfAc:
                Stroke(Enumerable.Range(0, 17).Select(i => new Vector2(-0.48f + 0.06f * i, 0.24f * Mathf.Sin(Mathf.Tau * i / 16f))).ToArray());
                break;
            case ElectricSignKind.NoWire:
                Diamond(0.62f, 0.03f, White);
                Diamond(0.4f, 0.04f, Blue);
                Diamond(0.13f, 0.05f, White);
                break;
            case ElectricSignKind.NoWireStraight:
                // Up: the board is measured from the bottom.
                Angle(new Vector2(0f, 1f));
                break;
            case ElectricSignKind.NoWireLeft:
                Angle(Vector2.Left);
                break;
            case ElectricSignKind.NoWireRight:
                Angle(Vector2.Right);
                break;
        }
        return Boards[kind] = b.Build();
    }
}
