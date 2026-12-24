using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Signals;

/// <summary>A locked way from one signal to the next.</summary>
public sealed class Route
{
    /// <summary>Null for a route that starts where a train stands.</summary>
    public required int? StartSignal { get; init; }
    public required IReadOnlyList<TrackTravel> Path { get; set; }
    public required bool IsShunting { get; init; }
    /// <summary>It leads to taken track, so its signal stays at stop and calls the train on.</summary>
    public bool IsCallOn { get; init; }
    /// <summary>Signalled speed the switches allow; 0 means no restriction.</summary>
    public required int SwitchSpeed { get; init; }
    /// <summary>Open line beyond the end that this route claims the direction of.</summary>
    public required IReadOnlyList<TrackTravel> Line { get; set; }

    /// <summary>It ends on open track, for a train that stops there.</summary>
    public required bool IsOpen { get; init; }

    /// <summary>Segments not yet released, in travel order.</summary>
    internal List<int> Locked { get; set; } = [];
    internal HashSet<int> Used { get; set; } = [];
    /// <summary>A train has passed the start signal.</summary>
    public bool IsEntered { get; internal set; }
}

/// <summary>What the interlocking remembers, to be kept in a file.</summary>
/// <param name="Halves">What segments were split into.</param>
public sealed record SavedControl(
    IReadOnlyList<SavedRoute> Routes, IReadOnlyList<int> Occupied, IReadOnlyDictionary<int, int> Switches,
    IReadOnlyDictionary<int, bool> Directions, IReadOnlyDictionary<int, IReadOnlyList<int>> Halves);

public sealed record SavedRoute(
    int? StartSignal, IReadOnlyList<TrackTravel> Path, bool IsShunting, bool IsCallOn, int SwitchSpeed, IReadOnlyList<TrackTravel> Line, bool IsOpen,
    IReadOnlyList<int> Locked, IReadOnlyList<int> Used, bool IsEntered);

/// <summary>Routes that would be set together, or why they cannot be.</summary>
public sealed record RoutePlan(IReadOnlyList<Route> Routes, IReadOnlyList<TrackTravel> Path, string? Problem)
{
    public bool IsValid => Problem == null;
}

/// <summary>
/// Keeps trains apart: sets and releases routes, holds switches, watches occupancy and
/// decides what every signal shows. Has no visuals, so schedules can use it directly.
/// </summary>
public sealed class Interlocking
{
    /// <summary>In km/h. Drivers cannot read signals reliably at more than this, so track needs ETCS for it.</summary>
    public const int MostWithoutEtcs = 160;
    /// <summary>For trains that go on sight, in km/h (SŽ D1, article 23).</summary>
    public const int SpeedOnSight = 40;

    public TrackNetwork Network { get; }

    public event Action? Changed;

    public IReadOnlyList<Route> Routes => _routes;
    /// <summary>Track marked by hand or by <see cref="SetOccupied"/>, without standing vehicles.</summary>
    public IReadOnlySet<int> Occupied => _occupied;

    private readonly List<Route> _routes = [];
    private readonly HashSet<int> _occupied = [];
    private HashSet<int> _standing = [];
    // At a switch joint: the segment chosen on the side with two.
    private readonly Dictionary<int, int> _switches = new();
    // The direction trains were last let onto a segment.
    private readonly Dictionary<int, bool> _directions = new();
    // Remembers splits, so routes and occupancy follow the track when it is split or that is undone.
    private readonly Dictionary<int, (int First, int Second)> _halves = new();
    private readonly Dictionary<int, int> _wholes = new();
    // Finding these means following the line back a long way.
    private readonly Dictionary<TrackTravel, int> _lineSpeeds = new();

    public Interlocking(TrackNetwork network)
    {
        Network = network;
        network.SegmentSplit += (whole, first, second) =>
        {
            _halves[whole] = (first, second);
            _wholes[first] = _wholes[second] = whole;
        };
        network.Changed += OnNetworkChanged;
    }

    public SavedControl Save() => new(
        _routes.Select(r => new SavedRoute(r.StartSignal, r.Path, r.IsShunting, r.IsCallOn, r.SwitchSpeed, r.Line, r.IsOpen, r.Locked, [.. r.Used], r.IsEntered)).ToList(),
        [.. _occupied],
        // Some may still name a leg that is gone.
        _switches.Where(s => Network.Segments.ContainsKey(s.Value)).ToDictionary(), _directions, _halves.ToDictionary(h => h.Key, h => (IReadOnlyList<int>)[h.Value.First, h.Value.Second]));

    /// <summary>Forgets everything, before the network is replaced.</summary>
    internal void Clear()
    {
        _routes.Clear();
        _occupied.Clear();
        _standing = [];
        _switches.Clear();
        _directions.Clear();
        _halves.Clear();
        _wholes.Clear();
        _lineSpeeds.Clear();
        Changed?.Invoke();
    }

    /// <summary>Continues from what was saved. The network has to be loaded already.</summary>
    internal void Load(SavedControl saved)
    {
        Clear();
        _routes.AddRange(saved.Routes.Select(r => new Route
        {
            StartSignal = r.StartSignal, Path = r.Path, IsShunting = r.IsShunting, IsCallOn = r.IsCallOn, SwitchSpeed = r.SwitchSpeed, Line = r.Line,
            IsOpen = r.IsOpen, Locked = [.. r.Locked], Used = [.. r.Used], IsEntered = r.IsEntered,
        }));
        _occupied.UnionWith(saved.Occupied);
        foreach (var (node, segment) in saved.Switches)
            _switches[node] = segment;
        foreach (var (segment, forward) in saved.Directions)
            _directions[segment] = forward;
        foreach (var (whole, halves) in saved.Halves)
        {
            _halves[whole] = (halves[0], halves[1]);
            _wholes[halves[0]] = _wholes[halves[1]] = whole;
        }
        Changed?.Invoke();
    }

    public bool IsLocked(int segmentId) => _routes.Any(r => r.Locked.Contains(segmentId));

    public Route? RouteFrom(int signalId) => _routes.FirstOrDefault(r => r.StartSignal == signalId && !r.IsEntered);

    /// <summary>
    /// Works out routes from a signal to a joint that has a signal for the same direction, or is
    /// a track end. Main signals on the way get a route each.
    /// </summary>
    /// <param name="callOn">Main signals call trains on where the track is taken.</param>
    public RoutePlan Plan(int startSignal, int endNode, bool callOn = false)
    {
        var start = Network.Signals[startSignal];
        if (!start.CanStartRoute)
            return Refuse("Cesta začíná u vjezdového, cestového, odjezdového nebo seřaďovacího návěstidla či u stop značky");

        var first = Network.Departures(start).ToList();
        bool IsGoal(TrackTravel travel) => Network.NodeAtEnd(travel).Id == endNode &&
            IsRouteEnd(travel);
        bool IsTaken(TrackTravel travel) => IsLocked(travel.SegmentId) || IsOccupied(travel.SegmentId);

        // Prefer a free way; otherwise find any, to explain what is in the way.
        var path = (PathFinder.Search(Network, first, IsGoal, IsTaken)
            ?? PathFinder.Search(Network, first, IsGoal, _ => false))?.Travels;
        if (path == null)
            return Refuse("Tímto směrem tam žádná kolej nevede");

        bool shunting = start.Type == SignalType.Shunting || Network.SignalAtEnd(path[^1])?.Type == SignalType.Shunting;
        return PlanAlong(start, path, shunting, [], callOn && !shunting);
    }

    /// <summary>What <see cref="SetTrainRoute"/> would do.</summary>
    public RoutePlan PlanTrainRoute(
        TrackSignal? start, IReadOnlyList<TrackTravel> path, IReadOnlyCollection<int> own, bool shunting = false, bool callOn = false) =>
        PlanAlong(start, path, shunting, own, callOn);

    /// <summary>
    /// Sets train routes along exactly this way. Without a start signal the way begins under a
    /// standing train, whose own segments are not in its way. Shunting routes may end on taken track.
    /// </summary>
    public RoutePlan SetTrainRoute(
        TrackSignal? start, IReadOnlyList<TrackTravel> path, IReadOnlyCollection<int> own, bool shunting = false, bool callOn = false)
    {
        var plan = PlanTrainRoute(start, path, own, shunting, callOn);
        if (!plan.IsValid)
            return plan;
        if (start == null)
        {
            plan.Routes[0].IsEntered = true;
            plan.Routes[0].Used.UnionWith(own);
        }
        Set(plan);
        return plan;
    }

    /// <summary>Sets a train route from where a train stands in place of these routes, or leaves them if it cannot be set.</summary>
    public RoutePlan ReplaceWithTrainRoute(
        IReadOnlyCollection<Route> replaced, IReadOnlyList<TrackTravel> path, IReadOnlyCollection<int> own, bool shunting)
    {
        _routes.RemoveAll(replaced.Contains);
        var plan = SetTrainRoute(null, path, own, shunting);
        if (!plan.IsValid)
            _routes.AddRange(replaced);
        return plan;
    }

    private RoutePlan PlanAlong(TrackSignal? start, IReadOnlyList<TrackTravel> path, bool shunting, IReadOnlyCollection<int> own, bool callOn)
    {
        var routes = new List<Route>();
        var from = start;
        var leg = new List<TrackTravel>();
        for (int i = 0; i < path.Count; i++)
        {
            leg.Add(path[i]);
            var signal = Network.SignalAtEnd(path[i]);
            bool isLast = i == path.Count - 1;
            bool splits = signal != null && (signal.IsMain || (shunting && signal.Type == SignalType.Shunting));
            if (!isLast && !splits)
                continue;
            if (from is not { CanStartRoute: false })
            {
                var line = !shunting && signal is { IsAutomatic: true } ? LineFrom(signal) : [];
                int free = shunting && isLast ? leg.Count - 1 : leg.Count;
                var problem = FindConflict(leg, line, free, own);
                bool calls = problem != null && callOn && from is { IsControlled: true };
                if (calls)
                    problem = FindConflict(leg, line, AfterLastSwitch(leg), own);
                if (problem != null)
                    return new RoutePlan([], path, problem);
                routes.Add(new Route
                {
                    StartSignal = from?.Id,
                    Path = leg,
                    IsShunting = shunting,
                    IsCallOn = calls,
                    IsOpen = !IsRouteEnd(path[i]),
                    SwitchSpeed = SpeedOver(leg),
                    Line = line,
                    Locked = leg.Select(t => t.SegmentId).ToList(),
                });
            }
            from = signal;
            leg = [];
        }
        if (path.Select(t => t.SegmentId).Distinct().Count() != path.Count)
            return new RoutePlan([], path, "Cesta kříží sama sebe");
        return new RoutePlan(routes, path, null);
    }

    /// <summary>Sets every route of the plan for these two places, or none. Returns the plan.</summary>
    public RoutePlan SetRoute(int startSignal, int endNode, bool callOn = false)
    {
        var plan = Plan(startSignal, endNode, callOn);
        if (plan.IsValid)
            Set(plan);
        return plan;
    }

    private void Set(RoutePlan plan)
    {
        foreach (var route in plan.Routes)
        {
            _routes.Add(route);
            for (int i = 0; i + 1 < route.Path.Count; i++)
                SetSwitch(route.Path[i], route.Path[i + 1]);
            if (!route.IsShunting)
                foreach (var travel in route.Path.Concat(route.Line))
                    _directions[travel.SegmentId] = travel.Forward;
        }
        Changed?.Invoke();
    }

    public void Cancel(Route route)
    {
        if (_routes.Remove(route))
            Changed?.Invoke();
    }

    /// <summary>The speed a route is signalled with: the slower of its signal's setting and its switches.</summary>
    public int SpeedOf(Route route)
    {
        int speed = route.StartSignal is { } id ? Slower(Network.Signals[id].Speed, route.SwitchSpeed) : route.SwitchSpeed;
        return route.IsCallOn ? Slower(speed, SpeedOnSight) : speed;
    }

    /// <summary>The speed in km/h that a segment's curve and equipment allow; 0 means no restriction.</summary>
    public int SpeedOn(TrackTravel travel)
    {
        var segment = Network.Segments[travel.SegmentId];
        int equipped = segment.Equipment.Etcs ? 0 : MostWithoutEtcs;
        if (segment.Curve.IsStraight)
            return equipped;
        float radius = segment.Curve.Radius;
        // Plain curves are canted, so they can be taken faster than switches.
        if (!IsSwitchLeg(travel) && !IsSwitchLeg(TrackNetwork.Reverse(travel)))
            return Slower(equipped, Math.Max(20, (int)(4.3f * MathF.Sqrt(radius) / 5f) * 5));
        // Lights cannot show the speed of the fastest switches, but it holds all the same.
        int signalled = SignalAspect.SpeedForRadius(radius);
        return Slower(equipped, signalled > 0 ? signalled : (int)(SignalAspect.SwitchSpeed(radius) / 10f) * 10);
    }

    /// <summary>Whether the switches between two adjoining segments lie for passing from one to the other.</summary>
    public bool IsConnected(TrackTravel from, TrackTravel to) =>
        NextOn(from) == to && NextOn(TrackNetwork.Reverse(to)) == TrackNetwork.Reverse(from);

    /// <summary>
    /// Sets switches that no route takes care of, on a way beyond an automatic signal. False if
    /// they lie wrong and cannot be moved now.
    /// </summary>
    public bool LaySwitches(IReadOnlyList<TrackTravel> way)
    {
        if (Enumerable.Range(0, way.Count - 1).All(i => IsConnected(way[i], way[i + 1])))
            return true;
        if (FindConflict(way, [], way.Count, []) != null)
            return false;
        for (int i = 0; i + 1 < way.Count; i++)
            SetSwitch(way[i], way[i + 1]);
        foreach (var travel in way)
            _directions[travel.SegmentId] = travel.Forward;
        Changed?.Invoke();
        return true;
    }

    /// <summary>What travel over a segment became after the track was split or that was undone; empty if it is gone.</summary>
    public IReadOnlyList<TrackTravel> Current(TrackTravel travel)
    {
        if (Network.Segments.ContainsKey(travel.SegmentId))
            return [travel];
        var parts = Successors(travel.SegmentId);
        return (travel.Forward ? parts : parts.Reverse()).Select(id => travel with { SegmentId = id }).ToList();
    }

    /// <summary>The section around a segment: up to dividing signals, through switches as they lie.</summary>
    public IReadOnlyList<int> SectionAt(int segmentId)
    {
        var section = new List<int> { segmentId };
        foreach (bool forward in new[] { true, false })
        {
            var travel = new TrackTravel(segmentId, forward);
            while (!Network.IsDivided(Network.NodeAtEnd(travel)))
            {
                var options = Network.Continuations(travel).ToList();
                if (options.Count == 0)
                    break;
                int node = Network.NodeAtEnd(travel).Id;
                var next = Choose(node, options);
                // Coming from the leg the switch is not set for.
                var back = Network.Continuations(TrackNetwork.Reverse(next)).ToList();
                if (Choose(node, back).SegmentId != travel.SegmentId || section.Contains(next.SegmentId))
                    break;
                travel = next;
                section.Add(travel.SegmentId);
            }
        }
        return section;
    }

    /// <summary>Where a train goes after a segment with the switches as they lie, or null at an open end.</summary>
    public TrackTravel? NextOn(TrackTravel travel)
    {
        var options = Network.Continuations(travel).ToList();
        return options.Count == 0 ? null : Choose(Network.NodeAtEnd(travel).Id, options);
    }

    /// <summary>
    /// Tells which segments have vehicles standing on them. Like marking by hand, this holds
    /// signals at stop but leaves routes alone.
    /// </summary>
    public void SetStanding(IEnumerable<int> segmentIds)
    {
        var standing = segmentIds.ToHashSet();
        if (standing.SetEquals(_standing))
            return;
        _standing = standing;
        Changed?.Invoke();
    }

    /// <summary>
    /// Reports a train that has driven onto new segments, and all segments with vehicles on them
    /// now. Releases routes behind it.
    /// </summary>
    public void MoveTrain(IReadOnlyCollection<int> entered, IEnumerable<int> standing)
    {
        _standing = standing.ToHashSet();
        Release(entered);
    }

    /// <summary>Marked by hand, or with a vehicle on it.</summary>
    public bool IsOccupied(int segmentId) => _occupied.Contains(segmentId) || _standing.Contains(segmentId);

    /// <summary>
    /// Marks track by hand. Unlike a passing train this leaves routes alone: their signals
    /// drop to stop while the track is occupied and clear again after.
    /// </summary>
    public void MarkOccupied(IEnumerable<int> segmentIds, bool occupied)
    {
        if (occupied)
            _occupied.UnionWith(segmentIds);
        else
            _occupied.ExceptWith(segmentIds);
        Changed?.Invoke();
    }

    /// <summary>Reports a train on, or gone from, a segment. Releases routes behind it.</summary>
    public void SetOccupied(int segmentId, bool occupied)
    {
        if (occupied ? !_occupied.Add(segmentId) : !_occupied.Remove(segmentId))
            return;
        Release(occupied ? [segmentId] : []);
    }

    private void Release(IReadOnlyCollection<int> entered)
    {
        foreach (var route in _routes)
        {
            route.Used.UnionWith(route.Locked.Intersect(entered));
            if (entered.Contains(route.Path[0].SegmentId))
                route.IsEntered = true;
            while (route.Locked.Count > 1 && route.Used.Contains(route.Locked[0]) && !IsOccupied(route.Locked[0]))
                route.Locked.RemoveAt(0);
        }
        // Done once the whole train stands on the last segment.
        _routes.RemoveAll(r => r.IsEntered && r.Locked.Count == 1 && r.Used.Contains(r.Locked[0]));
        Changed?.Invoke();
    }

    public SignalAspect AspectOf(TrackSignal signal)
    {
        switch (signal.Type)
        {
            case SignalType.EtcsLocation or SignalType.SpeedBoard or SignalType.SpeedWarning:
                return SignalAspect.Dark;
            case SignalType.Distant:
                return Expecting(Announce(signal));
            case SignalType.Repeater:
                return Expecting(Announce(signal)) with { White = Lamp.On };
            case SignalType.Shunting:
                return IsPassedByRoute(signal) ? SignalAspect.ShuntingAllowed : SignalAspect.ShuntingForbidden;
        }

        if (IsCallingOn(signal))
            return SignalAspect.CallOn(signal.Type == SignalType.EtcsStop);
        if (!MayPass(signal))
            return signal.Type switch
            {
                SignalType.EtcsStop => SignalAspect.ShuntingForbidden,
                SignalType.EtcsBlock => SignalAspect.Dark,
                _ => SignalAspect.Stop,
            };
        var route = RouteFrom(signal.Id);
        if (route is { IsShunting: true })
            return SignalAspect.ShuntingAllowed;
        if (signal.Type is SignalType.EtcsStop or SignalType.EtcsBlock)
            return SignalAspect.EtcsProceed;
        var news = Announce(signal);
        return (Expecting(news) with { White = news.IsSudden ? Lamp.On : Lamp.Off }).WithSpeed(SpeedAt(signal));
    }

    /// <summary>The speed in km/h that a main signal's lower light gives now; 0 means no restriction.</summary>
    public int SpeedAt(TrackSignal signal) => RouteFrom(signal.Id) is { } route ? SpeedOf(route) : 0;

    /// <summary>
    /// The speed allowed past the switches behind a main signal, up to the next one: the one its
    /// upper light tells to expect if that is higher than the lower light's (SŽ D1, article 125).
    /// </summary>
    public int SpeedBeyondSwitches(TrackSignal signal)
    {
        var news = Announce(signal);
        return news.Stops ? SpeedAt(signal) : Faster(SpeedAt(signal), news.Speed);
    }

    /// <summary>The speed of the last board before a place, or 0 if there is none.</summary>
    public int LineSpeedOn(TrackTravel travel)
    {
        if (_lineSpeeds.TryGetValue(travel, out int known))
            return known;
        var seen = new HashSet<TrackTravel>();
        TrackTravel? back = TrackNetwork.Reverse(travel);
        while (back is { } on && seen.Add(on))
        {
            back = NextOn(on);
            if (back is { } previous && Network.SignalAtEnd(TrackNetwork.Reverse(previous)) is { Type: SignalType.SpeedBoard } board)
                return _lineSpeeds[travel] = board.Speed;
        }
        return _lineSpeeds[travel] = 0;
    }

    /// <summary>Metres that signals must have between them on a line with this speed, where 0 is unrestricted (SŽ D1, article 79).</summary>
    public static float BrakingDistanceFor(int lineSpeed) => lineSpeed switch { 0 or > 100 => 1000f, > 60 => 700f, _ => 400f };

    /// <summary>What is wrong with where a signal stands, or null if nothing is.</summary>
    public string? FindFault(TrackSignal signal)
    {
        if (signal.Type == SignalType.Block && GuardsSwitch(Network.Departures(signal)))
            return "Před výhybkou nesmí stát oddílové návěstidlo, patří sem vjezdové";
        if (signal.IsMain && MetresToNeutral(signal) < Electrification.RunUp)
            return $"Neutrální úsek začíná blíž než {Electrification.RunUp:0} m, vlak se k němu nemusí stihnout rozjet";
        if (signal.Type != SignalType.Distant)
            return null;
        var way = WayToNextMain(signal);
        float least = BrakingDistanceBefore(signal);
        return way.Count > 0 && Network.SignalAtEnd(way[^1]) is { IsMain: true } && LengthOf(way) < least
            ? $"Hlavní návěstidlo je blíž než {least:0} m, patří sem opakovací předvěst" : null;
    }

    private float MetresToNeutral(TrackSignal signal)
    {
        float metres = 0f;
        foreach (var travel in WayToNextMain(signal))
        {
            var segment = Network.Segments[travel.SegmentId];
            if (segment.Equipment.Catenary == Catenary.Neutral)
                return metres;
            metres += segment.Curve.Length;
        }
        return float.PositiveInfinity;
    }

    /// <summary>Whether there is a switch on the way before the next main signal. Block signals must not guard any.</summary>
    public bool GuardsSwitch(IEnumerable<TrackTravel> departures)
    {
        var seen = new HashSet<TrackTravel>();
        var options = departures.ToList();
        while (options.Count == 1 && seen.Add(options[0]))
        {
            var travel = options[0];
            if (Network.SignalAtEnd(travel) is { IsMain: true })
                return false;
            options = Network.Continuations(travel).ToList();
            if (options.Count == 1 && Network.Continuations(TrackNetwork.Reverse(options[0])).Count() > 1)
                return true;
        }
        return options.Count > 1;
    }

    /// <summary>Whether a main signal lets a train pass at stop, on sight.</summary>
    public bool IsCallingOn(TrackSignal signal) => RouteFrom(signal.Id) is { IsCallOn: true };

    /// <summary>Whether a train, or a shunting movement, may pass a main signal now. One that calls a train on is still at stop.</summary>
    public bool MayPass(TrackSignal signal)
    {
        if (signal.IsAutomatic)
        {
            var block = WayToNextMain(signal);
            return block.Count > 0 && block.All(t => !IsOccupied(t.SegmentId) &&
                (!_directions.TryGetValue(t.SegmentId, out bool forward) || forward == t.Forward));
        }
        if (RouteFrom(signal.Id) is not { IsCallOn: false } route)
            return false;
        var needed = route.IsShunting ? route.Path.SkipLast(1) : route.Path;
        return needed.All(t => !IsOccupied(t.SegmentId));
    }

    private static RoutePlan Refuse(string problem) => new([], [], problem);

    /// <summary>The index of the first segment from which on there is no switch any more.</summary>
    private int AfterLastSwitch(IReadOnlyList<TrackTravel> leg)
    {
        int first = leg.Count - 1;
        while (first > 0 && Network.Continuations(leg[first - 1]).Count() == 1 && Network.Continuations(TrackNetwork.Reverse(leg[first])).Count() == 1)
            first--;
        return first;
    }

    /// <param name="free">How many segments from the start of the leg must not have a vehicle on them.</param>
    private string? FindConflict(
        IReadOnlyList<TrackTravel> leg, IReadOnlyList<TrackTravel> line, int free, IReadOnlyCollection<int> own)
    {
        for (int i = 0; i < leg.Count; i++)
        {
            if (own.Contains(leg[i].SegmentId))
                continue;
            if (IsLocked(leg[i].SegmentId))
                return "Kolej je v jiné postavené cestě";
            if (i < free && IsOccupied(leg[i].SegmentId))
                return "Kolej je obsazená";
        }

        foreach (var travel in leg.Concat(line))
        {
            var opposite = travel with { Forward = !travel.Forward };
            if (_routes.Any(r => !r.IsShunting && (r.Line.Contains(opposite) || r.Path.Contains(opposite))))
                return "Trať má souhlas pro opačný směr";
        }
        foreach (var travel in line)
            if (IsOccupied(travel.SegmentId) &&
                _directions.TryGetValue(travel.SegmentId, out bool forward) && forward != travel.Forward)
                return "Proti jede vlak";
        return null;
    }

    /// <summary>What to expect ahead of a signal, and in how many metres.</summary>
    /// <param name="IsSudden">It is slower than allowed until then, and nearer than the braking distance.</param>
    private readonly record struct News(bool Stops, int Speed, float Distance, bool IsSudden);

    private static SignalAspect Expecting(News news) => SignalAspect.Expecting(news.Stops, news.Speed);

    /// <summary>
    /// What the upper light tells. That is about the next main signal, unless that one has news which
    /// come too suddenly: then this one tells them already (SŽ D1, picture A.10).
    /// </summary>
    /// <param name="within">Metres beyond which nothing matters to who asks.</param>
    private News Announce(TrackSignal signal, float within = float.PositiveInfinity)
    {
        var way = RouteFrom(signal.Id)?.Path ?? WayToNextMain(signal);
        float distance = LengthOf(way);
        if (distance >= within)
            return new News(false, 0, distance, false);
        int speed = SpeedAt(signal);
        float least = BrakingDistanceBefore(signal);
        News Tell(bool stops, int expected, float metres) =>
            new(stops, expected, metres, metres < least && (stops || (expected > 0 && Slower(expected, speed) != speed)));

        // Track that just ends counts as a signal at stop.
        if (way.Count == 0 || Network.SignalAtEnd(way[^1]) is not { IsMain: true } next || !MayPass(next) || RouteFrom(next.Id) is { IsShunting: true })
            return Tell(true, 0, distance);
        var beyond = Announce(next, Mathf.Min(within - distance, BrakingDistanceBefore(next)));
        return beyond.IsSudden ? Tell(beyond.Stops, beyond.Speed, distance + beyond.Distance) : Tell(false, SpeedAt(next), distance);
    }

    private float BrakingDistanceBefore(TrackSignal signal) =>
        Network.Departures(signal).ToList() is { Count: > 0 } departures ? BrakingDistanceFor(LineSpeedOn(departures[0])) : BrakingDistanceFor(0);

    private float LengthOf(IEnumerable<TrackTravel> way) => way.Sum(t => Network.Segments[t.SegmentId].Curve.Length);

    /// <summary>Whether a shunting signal lies on a route, and no train has passed it there yet.</summary>
    private bool IsPassedByRoute(TrackSignal signal)
    {
        if (RouteFrom(signal.Id) != null)
            return MayPass(signal);
        var beyond = Network.Departures(signal).ToList();
        return _routes.Any(r => r.Path.Skip(1).Any(t => beyond.Contains(t) && !r.Used.Contains(t.SegmentId)));
    }

    /// <summary>Segments up to the next main signal for the same direction, as the switches lie.</summary>
    private List<TrackTravel> WayToNextMain(TrackSignal signal) =>
        Follow(signal, s => s.IsMain);

    /// <summary>Open line up to the next signal that is not automatic.</summary>
    private List<TrackTravel> LineFrom(TrackSignal signal) =>
        Follow(signal, s => s.IsControlled);

    private List<TrackTravel> Follow(TrackSignal signal, Func<TrackSignal, bool> endsAt)
    {
        var way = new List<TrackTravel>();
        // Track may run in a circle.
        var seen = new HashSet<TrackTravel>();
        var options = Network.Departures(signal).ToList();
        while (options.Count > 0)
        {
            int node = way.Count == 0 ? signal.NodeId : Network.NodeAtEnd(way[^1]).Id;
            var travel = Choose(node, options);
            if (!seen.Add(travel))
                break;
            way.Add(travel);
            if (Network.SignalAtEnd(travel) is { } next && endsAt(next))
                break;
            options = Network.Continuations(travel).ToList();
        }
        return way;
    }

    private TrackTravel Choose(int node, List<TrackTravel> options)
    {
        if (options.Count == 1)
            return options[0];
        if (_switches.TryGetValue(node, out int chosen))
            foreach (var option in options)
                if (option.SegmentId == chosen)
                    return option;
        return options.MaxBy(t => Network.Segments[t.SegmentId].Curve.Radius);
    }

    private void SetSwitch(TrackTravel from, TrackTravel to)
    {
        _lineSpeeds.Clear();
        int node = Network.NodeAtEnd(from).Id;
        if (Network.Continuations(from).Count() > 1)
            _switches[node] = to.SegmentId;
        else if (Network.Continuations(to with { Forward = !to.Forward }).Count() > 1)
            _switches[node] = from.SegmentId;
    }

    /// <summary>The lowest speed over the curved switch legs of a way.</summary>
    private int SpeedOver(List<TrackTravel> way)
    {
        int slowest = 0;
        foreach (var travel in way)
        {
            var curve = Network.Segments[travel.SegmentId].Curve;
            if (curve.IsStraight || (!IsSwitchLeg(travel) && !IsSwitchLeg(travel with { Forward = !travel.Forward })))
                continue;
            slowest = Slower(slowest, SignalAspect.SpeedForRadius(curve.Radius));
        }
        return slowest;
    }

    /// <summary>The lower speed, where 0 means unrestricted.</summary>
    public static int Slower(int a, int b) => a == 0 ? b : b == 0 ? a : Math.Min(a, b);

    /// <summary>The higher speed, where 0 means unrestricted.</summary>
    public static int Faster(int a, int b) => a == 0 || b == 0 ? 0 : Math.Max(a, b);

    /// <summary>Whether a route may end with this segment.</summary>
    public bool IsRouteEnd(TrackTravel travel) =>
        Network.SignalAtEnd(travel) is { DividesTrack: true } || !Network.Continuations(travel).Any();

    /// <summary>Whether the segment ends on the two-way side of a switch.</summary>
    private bool IsSwitchLeg(TrackTravel travel)
    {
        var beyond = Network.Continuations(travel).ToList();
        return beyond.Count == 1 && Network.Continuations(beyond[0] with { Forward = !beyond[0].Forward }).Count() > 1;
    }

    private void OnNetworkChanged()
    {
        _lineSpeeds.Clear();
        foreach (int id in _occupied.Where(id => !Network.Segments.ContainsKey(id)).ToList())
        {
            _occupied.Remove(id);
            _occupied.UnionWith(Successors(id));
        }
        foreach (int id in _directions.Keys.Where(id => !Network.Segments.ContainsKey(id)).ToList())
        {
            _directions.Remove(id, out bool forward);
            foreach (int successor in Successors(id))
                _directions[successor] = forward;
        }
        foreach (var route in _routes)
            Follow(route);
        foreach (int id in _switches.Keys.Where(id => !Network.Nodes.ContainsKey(id)).ToList())
            _switches.Remove(id);
        _routes.RemoveAll(r => !IsIntact(r));
        Changed?.Invoke();
    }

    /// <summary>What a vanished segment became: its halves, or the whole it was split from.</summary>
    private IReadOnlyList<int> Successors(int id)
    {
        List<int>? Halves(int part)
        {
            if (Network.Segments.ContainsKey(part))
                return [part];
            if (!_halves.TryGetValue(part, out var halves))
                return null;
            // Losing one half means the track was removed, not split.
            return Halves(halves.First) is { } first && Halves(halves.Second) is { } second ? [.. first, .. second] : null;
        }
        if (Halves(id) is { } parts)
            return parts;
        while (_wholes.TryGetValue(id, out id))
            if (Network.Segments.ContainsKey(id))
                return [id];
        return [];
    }

    /// <summary>Moves a route onto the segments its track now consists of.</summary>
    private void Follow(Route route)
    {
        if (route.Path.Concat(route.Line).All(t => Network.Segments.ContainsKey(t.SegmentId)))
            return;

        // Kept as it is when gone, so the route is seen to be broken.
        IEnumerable<TrackTravel> Current(TrackTravel travel) => this.Current(travel) is { Count: > 0 } parts ? parts : [travel];
        var locked = route.Locked.ToHashSet();
        route.Locked = route.Path.Where(t => locked.Contains(t.SegmentId)).SelectMany(Current)
            .Select(t => t.SegmentId).Distinct().ToList();
        route.Used = route.Path.Where(t => route.Used.Contains(t.SegmentId)).SelectMany(Current)
            .Select(t => t.SegmentId).ToHashSet();
        route.Path = route.Path.SelectMany(Current).Distinct().ToList();
        route.Line = route.Line.SelectMany(Current).Distinct().ToList();
        if (IsIntact(route))
            for (int i = 0; i + 1 < route.Path.Count; i++)
                SetSwitch(route.Path[i], route.Path[i + 1]);
    }

    private bool IsIntact(Route route)
    {
        if (route.StartSignal is { } id && !(Network.Signals.TryGetValue(id, out var start) && start.CanStartRoute))
            return false;
        if (route.Path.Concat(route.Line).Any(t => !Network.Segments.ContainsKey(t.SegmentId)))
            return false;
        // A new main signal on the way, or a missing one at its end, makes it a different route.
        return !route.Path.SkipLast(1).Any(t => Network.SignalAtEnd(t) is { IsMain: true })
            && (route.IsOpen || IsRouteEnd(route.Path[^1]));
    }
}
