using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using static Slopsim.Tracks.TrackMesher;

namespace Slopsim.Tracks;

/// <summary>Owns the track network and keeps its 3D models up to date.</summary>
public partial class TrackView : Node3D
{
    private const float BedTop = 0.3f;
    private const float RailBottom = 0.36f;
    public const float RailTop = 0.52f;
    private const float RailCentre = 0.75f;
    public const float WireHeight = 6f;

    [Export] public Texture2D BallastTexture { get; set; } = null!;

    public TrackNetwork Network { get; } = new();

    // The record a model was built from tells whether the model is still current.
    private readonly Dictionary<int, (TrackSegment Segment, Node3D Model)> _models = new();
    private readonly Dictionary<int, (OverheadLine Line, Node3D Model)> _overheads = new();
    private readonly OverheadModel _overheadModel = new();
    // What the masts were planned for.
    private (object, object, object, object)? _planned;
    private HashSet<TrackSignal> _hung = [];

    /// <summary>The catenary of every electrified segment.</summary>
    public IReadOnlyDictionary<int, OverheadLine> Overheads { get; private set; } = new Dictionary<int, OverheadLine>();

    private StandardMaterial3D _ballast = null!;
    private readonly StandardMaterial3D _slab = Paint(0.66f, 0.66f, 0.64f);
    private readonly StandardMaterial3D _rail = Paint(0.40f, 0.32f, 0.28f);
    private readonly StandardMaterial3D _concrete = Paint(0.74f, 0.73f, 0.70f);
    private readonly StandardMaterial3D _wood = Paint(0.33f, 0.23f, 0.16f);
    private readonly StandardMaterial3D _balise = Paint(0.95f, 0.78f, 0.10f);

    public override void _Ready()
    {
        _ballast = new StandardMaterial3D
        {
            AlbedoTexture = BallastTexture,
            TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
            Roughness = 1f,
        };
        Network.Changed += Refresh;
    }

    private void Refresh()
    {
        foreach (var (id, (segment, model)) in _models.ToList())
        {
            if (ReferenceEquals(Network.Segments.GetValueOrDefault(id), segment))
                continue;
            model.QueueFree();
            _models.Remove(id);
        }
        foreach (var segment in Network.Segments.Values)
        {
            if (_models.ContainsKey(segment.Id))
                continue;
            var model = BuildTrack(segment);
            AddChild(model);
            _models[segment.Id] = (segment, model);
        }
        RefreshOverheads();
    }

    private void RefreshOverheads()
    {
        // Masts are shared between tracks, so all are planned at once; only what differs is built.
        var hung = Network.Signals.Values.Where(s => s.IsHung).ToHashSet();
        if (_planned is var (segments, platforms, crosswalks, bare) && ReferenceEquals(segments, Network.Segments)
            && ReferenceEquals(platforms, Network.Platforms) && ReferenceEquals(crosswalks, Network.Crosswalks)
            && ReferenceEquals(bare, Network.BareSpots) && hung.SetEquals(_hung))
            return;
        (_planned, _hung) = ((Network.Segments, Network.Platforms, Network.Crosswalks, Network.BareSpots), hung);
        Overheads = OverheadPlanner.Plan(Network);
        foreach (var (id, (line, model)) in _overheads.ToList())
        {
            if (Overheads.TryGetValue(id, out var current) && current.IsSame(line))
                continue;
            model.QueueFree();
            _overheads.Remove(id);
        }
        foreach (var (id, line) in Overheads)
        {
            if (_overheads.ContainsKey(id))
                continue;
            var model = _overheadModel.Build(line);
            AddChild(model);
            _overheads[id] = (line, model);
        }
    }

    /// <summary>What a signal is fixed to. One to be hung up stands on the ground where there is no catenary.</summary>
    public SignalMount MountOf(TrackSignal signal)
    {
        if (!signal.IsHung)
            return SignalMount.Ground;
        foreach (var line in Overheads.Values)
        {
            var segment = line.Segment;
            if (segment.StartNode != signal.NodeId && segment.EndNode != signal.NodeId)
                continue;
            float at = segment.StartNode == signal.NodeId ? 0f : segment.Curve.Length;
            foreach (var hang in line.Hangs)
                if (Mathf.Abs(hang.Along - at) < 1f)
                    return hang.IsFromBeam ? SignalMount.Beam : SignalMount.Pole;
        }
        return SignalMount.Ground;
    }

    private Node3D BuildTrack(TrackSegment segment)
    {
        var curve = segment.Curve;
        var equipment = segment.Equipment;
        var model = new Node3D { Name = $"Segment{segment.Id}" };
        void Add(Mesh mesh) => model.AddChild(new MeshInstance3D { Mesh = mesh });

        if (equipment.Bed == TrackBed.Ballast)
            Add(Sweep(curve, _ballast,
                new Vector2[] { new(-2.3f, 0f), new(-1.6f, BedTop), new(1.6f, BedTop), new(2.3f, 0f) }));
        else
            Add(Sweep(curve, _slab, Box(0f, 3f, 0f, BedTop + 0.01f)));
        Add(Sweep(curve, _rail,
            Box(-RailCentre, 0.13f, RailBottom, RailTop), Box(RailCentre, 0.13f, RailBottom, RailTop)));

        bool wood = equipment.Sleepers == Sleepers.Wood;
        model.AddChild(Repeat(new Vector3(2.5f, 0.16f, wood ? 0.24f : 0.28f), wood ? _wood : _concrete,
            Spread(curve.Length, 0.65f).Select(at => Place(curve, at, height: 0.28f)).ToList()));

        if (equipment.Etcs)
        {
            // Pairs, so a train can tell which way it is going.
            var balises = Spread(curve.Length, 100f)
                .SelectMany(at => new[] { at - 1.5f, at + 1.5f })
                .Where(at => at > 0f && at < curve.Length)
                .Select(at => Place(curve, at, height: 0.41f)).ToList();
            model.AddChild(Repeat(new Vector3(0.5f, 0.1f, 0.7f), _balise, balises));
        }
        return model;
    }

    private static StandardMaterial3D Paint(float r, float g, float b) =>
        new() { AlbedoColor = new Color(r, g, b), Roughness = 1f };
}
