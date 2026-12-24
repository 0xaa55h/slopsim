using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;

namespace Slopsim.Tracks;

/// <summary>Owns the track network and keeps its 3D models up to date.</summary>
public partial class TrackView : Node3D
{
    public const float RailTop = 0.52f;
    public const float WireHeight = 6f;

    public TrackNetwork Network { get; } = new();

    // The record a model was built from tells whether the model is still current.
    private readonly Dictionary<int, (TrackSegment Segment, Node3D Model)> _models = new();
    private readonly Dictionary<int, (OverheadLine Line, Node3D Model)> _overheads = new();
    private readonly OverheadModel _overheadModel = new();
    // What the masts were planned for.
    private (object, object, object, object, object)? _planned;
    private HashSet<TrackSignal> _hung = [];

    /// <summary>The catenary of every electrified segment.</summary>
    public IReadOnlyDictionary<int, OverheadLine> Overheads { get; private set; } = new Dictionary<int, OverheadLine>();

    public override void _Ready()
    {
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
            var model = TrackModel.Build(segment);
            AddChild(model);
            _models[segment.Id] = (segment, model);
        }
        RefreshOverheads();
    }

    private void RefreshOverheads()
    {
        // Masts are shared between tracks, so all are planned at once; only what differs is built.
        var hung = Network.Signals.Values.Where(s => s.IsHung).ToHashSet();
        if (_planned is var (segments, platforms, crosswalks, buildings, bare) && ReferenceEquals(segments, Network.Segments)
            && ReferenceEquals(platforms, Network.Platforms) && ReferenceEquals(crosswalks, Network.Crosswalks)
            && ReferenceEquals(buildings, Network.Buildings) && ReferenceEquals(bare, Network.BareSpots) && hung.SetEquals(_hung))
            return;
        (_planned, _hung) = ((Network.Segments, Network.Platforms, Network.Crosswalks, Network.Buildings, Network.BareSpots), hung);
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
}
