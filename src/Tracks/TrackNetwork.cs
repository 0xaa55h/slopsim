using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Godot;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Stations;

namespace Slopsim.Tracks;

/// <summary>A joint. Its heading splits it into two sides; trains pass from one side to the other.</summary>
public sealed record TrackNode(int Id, Vector2 Position, float Heading);

/// <param name="Fixed">Part of the map: the player cannot remove it.</param>
public sealed record TrackSegment(
    int Id, TrackCurve Curve, int StartNode, int EndNode, TrackEquipment Equipment, bool Fixed = false);

/// <summary>A place on the network: metres from the segment's start.</summary>
public readonly record struct TrackPosition(int SegmentId, float Distance);

/// <summary>Travel along a segment, from its start to its end if forward.</summary>
public readonly record struct TrackTravel(int SegmentId, bool Forward);

/// <summary>
/// Where a new track may start or end. <paramref name="Headings"/> are the directions it may
/// leave in; empty on free ground, where any will do. A guide keeps it beside other track.
/// </summary>
public sealed record TrackAnchor(
    Vector2 Position, IReadOnlyList<float> Headings, int? NodeId = null, int? SegmentId = null,
    TrackGuide? Guide = null)
{
    public bool IsAttached => NodeId != null || SegmentId != null;

    public static TrackAnchor Free(Vector2 position) => new(position, []);
}

/// <summary>A part of a segment, in metres from its start, and what it is to be fitted with.</summary>
public readonly record struct RefitPart(int SegmentId, float From, float To, TrackEquipment Equipment);

/// <summary>One new track: where it starts and ends, and the curves between.</summary>
public sealed record TrackJob(TrackAnchor Start, TrackAnchor End, IReadOnlyList<TrackCurve> Curves);

/// <summary>Everything a network consists of, to be kept in a file.</summary>
public sealed record SavedNetwork(
    IReadOnlyList<TrackNode> Nodes, IReadOnlyList<TrackSegment> Segments, IReadOnlyList<TrackSignal> Signals, IReadOnlyList<Platform> Platforms,
    IReadOnlyList<Crosswalk> Crosswalks, IReadOnlyList<StationBuilding> Buildings, IReadOnlyList<NamedStation> Stations,
    IReadOnlyList<Vector2> BareSpots, int NextId, IReadOnlyList<Plant>? Planted = null, IReadOnlyList<Vector2>? Felled = null);

/// <summary>Joints, segments, signals and what belongs to stations, with undo. Segments are immutable: any change makes a new record.</summary>
public sealed class TrackNetwork
{
    private sealed record State(
        ImmutableDictionary<int, TrackNode> Nodes,
        ImmutableDictionary<int, TrackSegment> Segments,
        ImmutableDictionary<int, TrackSignal> Signals,
        ImmutableDictionary<int, Platform> Platforms,
        ImmutableDictionary<int, Crosswalk> Crosswalks,
        ImmutableDictionary<int, StationBuilding> Buildings,
        ImmutableDictionary<int, NamedStation> Stations,
        ImmutableList<Vector2> BareSpots,
        ImmutableHashSet<Plant> Planted,
        ImmutableHashSet<Vector2I> Felled);

    private static readonly State Empty = new(
        ImmutableDictionary<int, TrackNode>.Empty,
        ImmutableDictionary<int, TrackSegment>.Empty,
        ImmutableDictionary<int, TrackSignal>.Empty,
        ImmutableDictionary<int, Platform>.Empty,
        ImmutableDictionary<int, Crosswalk>.Empty,
        ImmutableDictionary<int, StationBuilding>.Empty,
        ImmutableDictionary<int, NamedStation>.Empty,
        ImmutableList<Vector2>.Empty,
        ImmutableHashSet<Plant>.Empty,
        ImmutableHashSet<Vector2I>.Empty);

    private State _state = Empty;
    // From a track to the masts that belong to it.
    private const float MastReach = 4f;

    private readonly Stack<State> _undo = new();
    private readonly List<Rect2> _obstacles = [];
    private int _nextId = 1;
    private ImmutableDictionary<int, TrackSegment>? _indexed;
    private Dictionary<int, List<TrackSegment>> _segmentsAt = new();
    private readonly ReadCopy<TrackNode> _nodes = new();
    private readonly ReadCopy<TrackSegment> _segments = new();
    private ImmutableDictionary<int, TrackSignal>? _indexedSignals;
    private ILookup<int, TrackSignal> _signalsAt = Array.Empty<TrackSignal>().ToLookup(s => s.NodeId);

    public event Action? Changed;

    /// <summary>A segment became two, given in order from its start. Raised before <see cref="Changed"/>.</summary>
    public event Action<int, int, int>? SegmentSplit;

    public IReadOnlyDictionary<int, TrackNode> Nodes => _nodes.Of(_state.Nodes);
    public IReadOnlyDictionary<int, TrackSegment> Segments => _segments.Of(_state.Segments);
    public IReadOnlyDictionary<int, TrackSignal> Signals => _state.Signals;
    public IReadOnlyDictionary<int, Platform> Platforms => _state.Platforms;
    public IReadOnlyDictionary<int, Crosswalk> Crosswalks => _state.Crosswalks;
    public IReadOnlyDictionary<int, StationBuilding> Buildings => _state.Buildings;
    /// <summary>The names of stations, which come and go with their platforms and buildings.</summary>
    public IReadOnlyDictionary<int, NamedStation> Stations => _state.Stations;

    /// <summary>Where the player wants no mast of the catenary.</summary>
    public IReadOnlyList<Vector2> BareSpots => _state.BareSpots;

    /// <summary>Trees and bushes the player has planted.</summary>
    public IReadOnlySet<Plant> Planted => _state.Planted;

    /// <summary>The cells of those that grew by themselves until the player felled them.</summary>
    public IReadOnlySet<Vector2I> Felled => _state.Felled;

    /// <summary>Ground no track may cross.</summary>
    public IReadOnlyList<Rect2> Obstacles => _obstacles;

    public void AddObstacle(Rect2 area) => _obstacles.Add(area);

    /// <summary>Adds track that belongs to the map. It cannot be undone or removed.</summary>
    public void AddFixed(TrackCurve curve, TrackEquipment equipment)
    {
        if (_undo.Count > 0)
            throw new InvalidOperationException("Map track must come before the player's.");
        AddSegment(curve, AddNode(curve.Start, curve.Heading).Id, AddNode(curve.End, curve.EndHeading).Id, equipment, true);
        Changed?.Invoke();
    }

    public SavedNetwork Save() => new(
        [.. _state.Nodes.Values], [.. _state.Segments.Values], [.. _state.Signals.Values], [.. _state.Platforms.Values],
        [.. _state.Crosswalks.Values], [.. _state.Buildings.Values], [.. _state.Stations.Values], _state.BareSpots, _nextId,
        [.. _state.Planted], [.. _state.Felled.Select(c => new Vector2(c.X, c.Y))]);

    /// <summary>Puts another network in the place of this one. There is no way back to it by undoing.</summary>
    public void Load(SavedNetwork saved)
    {
        _undo.Clear();
        // Whoever shows it must not take new things for old ones that had the same number.
        _state = Empty;
        Changed?.Invoke();
        _state = new State(
            saved.Nodes.ToImmutableDictionary(n => n.Id), saved.Segments.ToImmutableDictionary(s => s.Id), saved.Signals.ToImmutableDictionary(s => s.Id),
            saved.Platforms.ToImmutableDictionary(p => p.Id), saved.Crosswalks.ToImmutableDictionary(c => c.Id),
            saved.Buildings.ToImmutableDictionary(b => b.Id), saved.Stations.ToImmutableDictionary(s => s.Id), [.. saved.BareSpots],
            [.. saved.Planted ?? []], [.. (saved.Felled ?? []).Select(c => (Vector2I)c)]);
        _nextId = saved.NextId;
        Changed?.Invoke();
    }

    /// <summary>The nearest track position within range, if any.</summary>
    public TrackPosition? Find(Vector2 point, float range)
    {
        TrackPosition? best = null;
        foreach (var segment in Segments.Values)
        {
            if (!segment.Curve.MayBeWithin(point, range))
                continue;
            float along = segment.Curve.ClosestDistance(point);
            float distance = segment.Curve.PointAt(along).DistanceTo(point);
            if (distance > range)
                continue;
            range = distance;
            best = new TrackPosition(segment.Id, along);
        }
        return best;
    }

    /// <summary>Finds what a new track would attach to at a point: a joint, a track, or free ground.</summary>
    public TrackAnchor AnchorAt(Vector2 point, float range)
    {
        var node = _state.Nodes.Values
            .Where(n => n.Position.DistanceTo(point) <= range)
            .MinBy(n => n.Position.DistanceSquaredTo(point));
        if (node != null)
            return AnchorAt(node);

        if (Find(point, range) is not { } position)
            return TrackAnchor.Free(point);
        var curve = _state.Segments[position.SegmentId].Curve;
        float heading = curve.HeadingAt(position.Distance);
        return new TrackAnchor(
            curve.PointAt(position.Distance), [heading, heading + Mathf.Pi], SegmentId: position.SegmentId);
    }

    /// <summary>An existing joint. It has no headings if nothing more can be attached.</summary>
    public TrackAnchor AnchorAt(TrackNode node)
    {
        int ahead = SegmentsOnSide(node, true).Count();
        int behind = SegmentsOnSide(node, false).Count();
        var headings = new List<float>();
        // A switch would leave it unclear which track a signal here is for.
        bool passesSignal = ahead > 0 && behind > 0 && _state.Signals.Values.Any(s => s.NodeId == node.Id);
        if (ahead + behind < 3 && !passesSignal)
        {
            // New track must continue something on the other side.
            if (behind > 0 && ahead < 2)
                headings.Add(node.Heading);
            if (ahead > 0 && behind < 2)
                headings.Add(node.Heading + Mathf.Pi);
        }
        return new TrackAnchor(node.Position, headings, NodeId: node.Id);
    }

    /// <summary>Every way a train can go on after leaving the end of a segment. Two at a switch, none at an open end.</summary>
    public IEnumerable<TrackTravel> Continuations(TrackTravel travel)
    {
        var segment = Segments[travel.SegmentId];
        var node = Nodes[travel.Forward ? segment.EndNode : segment.StartNode];
        float heading = travel.Forward ? segment.Curve.EndHeading : segment.Curve.Heading + Mathf.Pi;
        return SegmentsOnSide(node, IsAhead(node, heading));
    }

    public TrackNode NodeAtEnd(TrackTravel travel)
    {
        var segment = Segments[travel.SegmentId];
        return Nodes[travel.Forward ? segment.EndNode : segment.StartNode];
    }

    /// <summary>
    /// Every joint where the track just ends, with the direction of trains that arrive there. Not
    /// those where it leaves the map.
    /// </summary>
    public IEnumerable<(TrackNode Node, float Heading, TrackSegment Segment)> DeadEnds()
    {
        foreach (var node in _state.Nodes.Values)
        {
            var ahead = SegmentsOnSide(node, true).ToList();
            var behind = SegmentsOnSide(node, false).ToList();
            if (ahead.Count > 0 == behind.Count > 0 || _obstacles.Any(o => o.HasPoint(node.Position)))
                continue;
            var last = _state.Segments[(ahead.Count > 0 ? ahead : behind)[0].SegmentId];
            yield return (node, node.Heading + (ahead.Count > 0 ? Mathf.Pi : 0f), last);
        }
    }

    /// <summary>The signal a train meets on reaching the end of a segment, if one faces it.</summary>
    public TrackSignal? SignalAtEnd(TrackTravel travel)
    {
        var curve = Segments[travel.SegmentId].Curve;
        var node = NodeAtEnd(travel);
        bool ahead = IsAhead(node, travel.Forward ? curve.EndHeading : curve.Heading + Mathf.Pi);
        return SignalsAt(node.Id).FirstOrDefault(s => s.Ahead == ahead);
    }

    /// <summary>Ways on for a train that passes a signal.</summary>
    public IEnumerable<TrackTravel> Departures(TrackSignal signal) =>
        SegmentsOnSide(_state.Nodes[signal.NodeId], signal.Ahead);

    /// <summary>The direction of trains a signal is for.</summary>
    public float HeadingOf(TrackSignal signal) =>
        _state.Nodes[signal.NodeId].Heading + (signal.Ahead ? 0f : Mathf.Pi);

    public bool CanPlaceSignal(TrackAnchor anchor)
    {
        if (anchor.NodeId is not { } id)
            return anchor.SegmentId != null;
        var node = _state.Nodes[id];
        return SegmentsOnSide(node, true).Count() < 2 && SegmentsOnSide(node, false).Count() < 2;
    }

    /// <summary>
    /// Track the player sees as one piece: up to the next dividing signal, switch or track end.
    /// </summary>
    public IReadOnlyList<int> StretchAt(int segmentId)
    {
        var stretch = new List<int> { segmentId };
        foreach (bool forward in new[] { true, false })
        {
            var travel = new TrackTravel(segmentId, forward);
            while (!IsDivided(NodeAtEnd(travel)))
            {
                var next = Continuations(travel).ToList();
                if (next.Count != 1 || Continuations(Reverse(next[0])).Count() != 1 || stretch.Contains(next[0].SegmentId)
                    || _state.Segments[next[0].SegmentId].Fixed != _state.Segments[segmentId].Fixed)
                    break;
                travel = next[0];
                stretch.Add(travel.SegmentId);
            }
        }
        return stretch;
    }

    /// <summary>Segments that touch a joint, from an index made anew whenever the track has changed.</summary>
    public IReadOnlyList<TrackSegment> SegmentsAt(int nodeId)
    {
        if (!ReferenceEquals(_indexed, _state.Segments))
        {
            _indexed = _state.Segments;
            _segmentsAt = _indexed.Values
                .SelectMany(s => new[] { s.StartNode, s.EndNode }.Distinct(), (Segment, Node) => (Segment, Node))
                .GroupBy(e => e.Node, e => e.Segment).ToDictionary(g => g.Key, g => g.ToList());
        }
        return _segmentsAt.TryGetValue(nodeId, out var segments) ? segments : [];
    }

    /// <summary>The signals that stand at a joint, one for each direction at most.</summary>
    public IEnumerable<TrackSignal> SignalsAt(int nodeId)
    {
        if (!ReferenceEquals(_indexedSignals, _state.Signals))
        {
            _indexedSignals = _state.Signals;
            _signalsAt = _indexedSignals.Values.ToLookup(s => s.NodeId);
        }
        return _signalsAt[nodeId];
    }

    /// <summary>Whether a signal here separates the track on both sides.</summary>
    public bool IsDivided(TrackNode node) => SignalsAt(node.Id).Any(s => s.DividesTrack);

    public static TrackTravel Reverse(TrackTravel travel) => travel with { Forward = !travel.Forward };

    /// <summary>
    /// Puts a signal on a track for trains with this heading, replacing any already there. The
    /// same type with another speed stays the same signal, so routes from it survive.
    /// </summary>
    public TrackSignal PlaceSignal(TrackAnchor anchor, float heading, SignalType type, int speed = 0, bool isHung = false)
    {
        if (!CanPlaceSignal(anchor))
            throw new ArgumentException("No signal can stand here.", nameof(anchor));
        _undo.Push(_state);
        var node = NodeFor(anchor, anchor.Position, heading);
        bool ahead = IsAhead(node, heading);
        var replaced = _state.Signals.Values.FirstOrDefault(s => s.NodeId == node.Id && s.Ahead == ahead);
        int id = replaced?.Type == type ? replaced.Id : _nextId++;
        var signal = new TrackSignal(id, node.Id, ahead, type, speed, isHung);
        var others = replaced == null ? _state.Signals : _state.Signals.Remove(replaced.Id);
        _state = _state with { Signals = others.Add(id, signal) };
        Changed?.Invoke();
        return signal;
    }

    /// <summary>Changes a standing signal in place. Routes that no longer make sense dissolve.</summary>
    public void ChangeSignal(int signalId, SignalType type, int speed, bool isHung = false)
    {
        var changed = _state.Signals[signalId] with { Type = type, Speed = speed, IsHung = isHung };
        if (changed == _state.Signals[signalId])
            return;
        _undo.Push(_state);
        _state = _state with { Signals = _state.Signals.SetItem(signalId, changed) };
        Changed?.Invoke();
    }

    /// <summary>Whether the place for the other direction is free.</summary>
    public bool CanTurnSignal(int signalId)
    {
        var signal = _state.Signals[signalId];
        return !_state.Signals.Values.Any(s => s.NodeId == signal.NodeId && s.Id != signalId);
    }

    /// <summary>Makes a signal serve the other direction. It becomes a new one, so its routes dissolve.</summary>
    public TrackSignal TurnSignal(int signalId)
    {
        if (!CanTurnSignal(signalId))
            throw new ArgumentException("Another signal stands there.", nameof(signalId));
        _undo.Push(_state);
        var old = _state.Signals[signalId];
        var turned = old with { Id = _nextId++, Ahead = !old.Ahead };
        _state = _state with { Signals = _state.Signals.Remove(signalId).Add(turned.Id, turned) };
        Changed?.Invoke();
        return turned;
    }

    public void RemoveSignal(int signalId)
    {
        _undo.Push(_state);
        _state = _state with { Signals = _state.Signals.Remove(signalId) };
        Changed?.Invoke();
    }

    /// <summary>Adds connected curves as one undoable step. Returns the joint at the far end.</summary>
    public TrackNode Build(TrackAnchor start, TrackAnchor end, IReadOnlyList<TrackCurve> curves, TrackEquipment equipment) =>
        Build([new TrackJob(start, end, curves)], equipment);

    /// <summary>Adds several tracks as one undoable step. Returns the far joint of the first.</summary>
    public TrackNode Build(IReadOnlyList<TrackJob> jobs, TrackEquipment equipment)
    {
        if (jobs.Count == 0 || jobs.Any(j => j.Curves.Count == 0))
            throw new ArgumentException("Nothing to build.", nameof(jobs));

        _undo.Push(_state);
        var ends = jobs.Select(j => AddTrack(j.Start, j.End, j.Curves, equipment)).ToList();
        Changed?.Invoke();
        return ends[0];
    }

    private TrackNode AddTrack(TrackAnchor start, TrackAnchor end, IReadOnlyList<TrackCurve> curves, TrackEquipment equipment)
    {
        var from = NodeFor(start, curves[0].Start, curves[0].Heading);
        for (int i = 0; i < curves.Count; i++)
        {
            var curve = curves[i];
            var to = i == curves.Count - 1
                ? NodeFor(end, curve.End, curve.EndHeading)
                : AddNode(curve.End, curve.EndHeading);
            AddSegment(curve, from.Id, to.Id, equipment);
            from = to;
        }
        return from;
    }

    /// <summary>Refits whole segments.</summary>
    public void SetEquipment(IReadOnlyCollection<int> segmentIds, TrackEquipment equipment) =>
        Refit(segmentIds.Select(id => new RefitPart(id, 0f, _state.Segments[id].Curve.Length, equipment)).ToList());

    /// <summary>
    /// Refits parts of different segments as one undoable step, dividing those that are not refitted
    /// whole. This also puts back masts that the player has taken away along them.
    /// </summary>
    public void Refit(IReadOnlyList<RefitPart> parts)
    {
        var bare = _state.BareSpots.RemoveAll(spot => parts.Any(p => IsBeside(_state.Segments[p.SegmentId], spot)));
        var changed = parts.Where(p => _state.Segments[p.SegmentId].Equipment != p.Equipment).ToList();
        if (changed.Count == 0 && bare.Count == _state.BareSpots.Count)
            return;
        _undo.Push(_state);
        _state = _state with { BareSpots = bare };
        foreach (var part in changed)
        {
            int id = part.SegmentId;
            // From the far end, so that the other distance stays right.
            if (part.To < _state.Segments[id].Curve.Length)
                id = Split(new TrackPosition(id, part.To)).First;
            if (part.From > 0f)
                id = Split(new TrackPosition(id, part.From)).Second;
            _state = _state with { Segments = _state.Segments.SetItem(id, _state.Segments[id] with { Equipment = part.Equipment }) };
        }
        Changed?.Invoke();
    }

    /// <summary>Removes track, except what belongs to the map.</summary>
    public void Remove(IReadOnlyCollection<int> segmentIds)
    {
        var removed = segmentIds.Select(id => _state.Segments[id]).Where(s => !s.Fixed).ToList();
        if (removed.Count == 0)
            return;
        _undo.Push(_state);
        var segments = _state.Segments.RemoveRange(removed.Select(s => s.Id));
        var unused = removed.SelectMany(s => new[] { s.StartNode, s.EndNode })
            .Where(id => !segments.Values.Any(s => s.StartNode == id || s.EndNode == id))
            .ToHashSet();
        var stranded = _state.Signals.Values.Where(s => unused.Contains(s.NodeId)).Select(s => s.Id);
        _state = _state with
        {
            Nodes = _state.Nodes.RemoveRange(unused), Segments = segments, Signals = _state.Signals.RemoveRange(stranded),
            // New track there gets all its masts again.
            BareSpots = _state.BareSpots.RemoveAll(spot =>
                removed.Any(s => IsBeside(s, spot)) && !segments.Values.Any(s => IsBeside(s, spot))),
        };
        Changed?.Invoke();
    }

    /// <summary>Adds a planned platform. It gets its own id, and a new station if it belongs to none.</summary>
    public Platform Add(Platform planned)
    {
        var (stations, station) = StationFor(planned.StationId);
        var platform = planned with { Id = _nextId++, StationId = station };
        Replace(_state with { Platforms = _state.Platforms.Add(platform.Id, platform), Stations = stations });
        return platform;
    }

    /// <summary>Adds a planned building in the same way.</summary>
    public StationBuilding Add(StationBuilding planned)
    {
        var (stations, station) = StationFor(planned.StationId);
        var building = planned with { Id = _nextId++, StationId = station };
        Replace(_state with { Buildings = _state.Buildings.Add(building.Id, building), Stations = stations });
        return building;
    }

    private (ImmutableDictionary<int, NamedStation> Stations, int Id) StationFor(int id)
    {
        if (_state.Stations.ContainsKey(id))
            return (_state.Stations, id);
        id = _nextId++;
        return (_state.Stations.Add(id, new NamedStation(id, NamedStation.NextName(_state.Stations.Values))), id);
    }

    public void RenameStation(int id, string name)
    {
        name = name.Trim();
        if (name != "" && _state.Stations.TryGetValue(id, out var station) && station.Name != name)
            Replace(_state with { Stations = _state.Stations.SetItem(id, station with { Name = name }) });
    }

    /// <summary>Adds a planned crosswalk. It gets its own id.</summary>
    public Crosswalk Add(Crosswalk planned)
    {
        var crosswalk = planned with { Id = _nextId++ };
        Replace(_state with { Crosswalks = _state.Crosswalks.Add(crosswalk.Id, crosswalk) });
        return crosswalk;
    }

    public void RemovePlatform(int id) => Replace(WithoutEmptyStations(_state with { Platforms = _state.Platforms.Remove(id) }));

    public void RemoveBuilding(int id) => Replace(WithoutEmptyStations(_state with { Buildings = _state.Buildings.Remove(id) }));

    private static State WithoutEmptyStations(State state)
    {
        var used = state.Platforms.Values.Select(p => p.StationId).Concat(state.Buildings.Values.Select(b => b.StationId)).ToHashSet();
        return state with { Stations = state.Stations.RemoveRange(state.Stations.Keys.Where(id => !used.Contains(id))) };
    }

    public void RemoveCrosswalk(int id) => Replace(_state with { Crosswalks = _state.Crosswalks.Remove(id) });

    /// <summary>Takes away the mast or gantry with a foot here.</summary>
    public void RemoveMast(Vector2 foot) => Replace(_state with { BareSpots = _state.BareSpots.Add(foot) });

    /// <summary>Plants some trees and bushes and fells others.</summary>
    /// <param name="continues">Belongs to the last change, so that one step undoes both.</param>
    public void ChangePlants(IReadOnlyCollection<Plant> planted, IReadOnlyCollection<Plant> felled, bool continues = false)
    {
        var grown = felled.Where(p => !_state.Planted.Contains(p)).Select(p => Vegetation.CellOf(p.Place));
        var next = _state with { Planted = _state.Planted.Except(felled).Union(planted), Felled = _state.Felled.Union(grown) };
        if (!continues)
            _undo.Push(_state);
        _state = next;
        Changed?.Invoke();
    }

    private static bool IsBeside(TrackSegment segment, Vector2 spot) => segment.Curve.MayBeWithin(spot, MastReach)
        && segment.Curve.PointAt(segment.Curve.ClosestDistance(spot)).DistanceTo(spot) < MastReach;

    private void Replace(State next)
    {
        _undo.Push(_state);
        _state = next;
        Changed?.Invoke();
    }

    public bool Undo()
    {
        if (!_undo.TryPop(out var previous))
            return false;
        _state = previous;
        Changed?.Invoke();
        return true;
    }

    private static bool IsAhead(TrackNode node, float heading) => Mathf.Cos(heading - node.Heading) > 0f;

    /// <summary>Segments leaving a joint on one side, as travel away from the joint.</summary>
    private IEnumerable<TrackTravel> SegmentsOnSide(TrackNode node, bool ahead)
    {
        foreach (var segment in SegmentsAt(node.Id))
        {
            if (segment.StartNode == node.Id && IsAhead(node, segment.Curve.Heading) == ahead)
                yield return new TrackTravel(segment.Id, true);
            if (segment.EndNode == node.Id && IsAhead(node, segment.Curve.EndHeading + Mathf.Pi) == ahead)
                yield return new TrackTravel(segment.Id, false);
        }
    }

    private TrackNode NodeFor(TrackAnchor anchor, Vector2 position, float heading)
    {
        if (anchor.NodeId is { } id)
            return _state.Nodes[id];
        if (anchor.SegmentId == null)
            return AddNode(position, heading);

        // Look the track up by place: the other end may have just split this segment.
        var found = Find(anchor.Position, 0.5f)
            ?? throw new InvalidOperationException("The track to attach to is gone.");
        return Split(found).Node;
    }

    private (TrackNode Node, int First, int Second) Split(TrackPosition position)
    {
        var segment = _state.Segments[position.SegmentId];
        var (first, second) = segment.Curve.Split(position.Distance);
        var node = AddNode(second.Start, second.Heading);
        _state = _state with { Segments = _state.Segments.Remove(segment.Id) };
        int firstId = AddSegment(first, segment.StartNode, node.Id, segment.Equipment, segment.Fixed);
        int secondId = AddSegment(second, node.Id, segment.EndNode, segment.Equipment, segment.Fixed);
        SegmentSplit?.Invoke(segment.Id, firstId, secondId);
        return (node, firstId, secondId);
    }

    private TrackNode AddNode(Vector2 position, float heading)
    {
        var node = new TrackNode(_nextId++, position, heading);
        _state = _state with { Nodes = _state.Nodes.Add(node.Id, node) };
        return node;
    }

    private int AddSegment(TrackCurve curve, int startNode, int endNode, TrackEquipment equipment, bool isFixed = false)
    {
        var segment = new TrackSegment(_nextId++, curve, startNode, endNode, equipment, isFixed);
        _state = _state with { Segments = _state.Segments.Add(segment.Id, segment) };
        return segment.Id;
    }

    /// <summary>
    /// A copy to read a table from, made when it is first read after a change. States share what they have
    /// in common, but looking through their tables takes many times longer than through this.
    /// </summary>
    private sealed class ReadCopy<T>
    {
        private ImmutableDictionary<int, T>? _table;
        private Dictionary<int, T> _copy = [];

        public IReadOnlyDictionary<int, T> Of(ImmutableDictionary<int, T> table)
        {
            if (!ReferenceEquals(table, _table))
                (_table, _copy) = (table, new Dictionary<int, T>(table));
            return _copy;
        }
    }
}
