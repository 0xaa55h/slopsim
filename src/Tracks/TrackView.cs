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

    private SquareModels<TrackSegment> _models = null!;
    private SquareModels<OverheadLine> _overheads = null!;
    // What the masts were planned for.
    private (object, object, object, object, object)? _planned;
    private HashSet<TrackSignal> _hung = [];

    /// <summary>The catenary of every electrified segment.</summary>
    public IReadOnlyDictionary<int, OverheadLine> Overheads { get; private set; } = new Dictionary<int, OverheadLine>();

    public override void _Ready()
    {
        // The record a model was built from tells whether the model is still current.
        _models = new(this, s => s, ReferenceEquals, TrackModel.Build);
        _overheads = new(this, l => l.Segment, (a, b) => a.IsSame(b), new OverheadModel().Build);
        Network.Changed += Refresh;
    }

    private void Refresh()
    {
        _models.Show(Network.Segments.Values);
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
        _overheads.Show(Overheads.Values);
    }

    /// <summary>What a signal is fixed to. One to be hung up stands on the ground where there is no catenary.</summary>
    public SignalMount MountOf(TrackSignal signal)
    {
        if (!signal.IsHung)
            return SignalMount.Ground;
        foreach (var segment in Network.SegmentsAt(signal.NodeId))
        {
            if (!Overheads.TryGetValue(segment.Id, out var line))
                continue;
            float at = segment.StartNode == signal.NodeId ? 0f : segment.Curve.Length;
            foreach (var hang in line.Hangs)
                if (Mathf.Abs(hang.Along - at) < 1f)
                    return hang.IsFromBeam ? SignalMount.Beam : SignalMount.Pole;
        }
        return SignalMount.Ground;
    }
}
