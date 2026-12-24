using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;

namespace Slopsim.Tracks;

/// <summary>What a signal is fixed to.</summary>
public enum SignalMount { Ground, Pole, Beam }

/// <summary>
/// Works out where the masts of all catenary stand. One or two tracks have a mast beside each
/// track. Three or more side by side, and tracks with no room beside them, share a gantry.
/// </summary>
public sealed class OverheadPlanner
{
    public const float PoleOffset = 2.9f;
    /// <summary>The tube that hangs from a beam stands this far beside the wire.</summary>
    public const float HangerOffset = 1.1f;

    private const float PoleClearance = 2.3f;
    // The outer masts of a gantry stand outside a tight group, not squeezed in between its tracks.
    private const float OuterClearance = 2.8f;
    // Tracks with more room between them do not count as side by side.
    private const float MostGap = 8f;
    // Tracks nearer than this are still parting at a switch, and count as one.
    private const float LeastGap = 3f;
    private const int GantryTracks = 3;
    private const float Reach = 100f;
    private const float LongestBeam = 32f;
    private const float SearchStep = 0.25f;
    private const float MaxSpacing = 60f;
    // The mast at a free end stands just inside it.
    private const float EndInset = 0.5f;
    // Something this near beyond a switch, as a share of the spacing, makes an own mast needless.
    private const float SharedWithin = 0.35f;
    private const float SharedEndWithin = 3f;
    private const float SharedSignalWithin = 1f;
    private const float PlatformMargin = 0.4f;
    // A beam reaches this much further to get past a platform.
    private const float PlatformDetour = 8f;
    private const float CrosswalkMargin = 0.6f;
    // Masts move a little along the track when it is changed. This far from where the player took
    // one away it still counts as the same mast.
    private const float BareAlong = 8f;
    private const float BareAcross = 1f;

    private sealed record Crossing(float Offset, TrackSegment Segment, float Along);

    private sealed record Draft(WireSupport Support, IReadOnlyList<(TrackSegment Segment, WireHang Hang)> Hangs);

    private readonly TrackNetwork _network;
    private readonly (TrackSegment Segment, Vector2 Middle, float Half)[] _tracks;
    private readonly Dictionary<int, List<(WireSupport Support, int Owner)>> _supports = new();
    private readonly Dictionary<int, List<(WireHang Hang, WireSupport Support, int Owner)>> _hangs = new();

    private OverheadPlanner(TrackNetwork network)
    {
        _network = network;
        _tracks = network.Segments.Values.OrderBy(s => s.Id)
            .Select(s => (s, s.Curve.PointAt(s.Curve.Length / 2f), s.Curve.Length / 2f)).ToArray();
    }

    /// <summary>The catenary of every electrified segment.</summary>
    public static IReadOnlyDictionary<int, OverheadLine> Plan(TrackNetwork network) => new OverheadPlanner(network).PlanAll();

    /// <summary>What a signal hung up here for trains with this heading would be fixed to.</summary>
    public static SignalMount MountAt(TrackNetwork network, TrackAnchor anchor, float heading)
    {
        TrackPosition? place = anchor.SegmentId is { } id
            ? new TrackPosition(id, network.Segments[id].Curve.ClosestDistance(anchor.Position)) : null;
        if (anchor.NodeId is { } node)
            place = network.Segments.Values.Where(s => IsWired(s) && (s.StartNode == node || s.EndNode == node))
                .Select(s => (TrackPosition?)new TrackPosition(s.Id, s.StartNode == node ? 0f : s.Curve.Length)).FirstOrDefault();
        if (place is not { } at || !IsWired(network.Segments[at.SegmentId]))
            return SignalMount.Ground;
        var planner = new OverheadPlanner(network);
        var segment = network.Segments[at.SegmentId];
        var headings = network.Signals.Values.Where(s => s.IsHung && s.NodeId == anchor.NodeId).Select(network.HeadingOf).Append(heading);
        return planner.DraftAt(segment, at.Distance, planner.Near(segment), SidesOf(segment, at.Distance, headings), 0) switch
        {
            null => SignalMount.Ground,
            { } draft when planner.IsBare(segment.Curve, draft.Support) => SignalMount.Ground,
            { Support.HasBeam: true } => SignalMount.Beam,
            _ => SignalMount.Pole,
        };
    }

    private static bool IsWired(TrackSegment segment) => segment.Equipment.Catenary != Catenary.None;

    private static TrackTravel Towards(TrackSegment segment, bool end) => new(segment.Id, end);

    /// <summary>Whether the wire ends here, as no electrified track goes on.</summary>
    private bool IsFreeEnd(TrackSegment segment, bool end) =>
        !_network.Continuations(Towards(segment, end)).Any(t => IsWired(_network.Segments[t.SegmentId]));

    /// <summary>Whether a neutral section ends here, at a wire with voltage.</summary>
    private bool IsCut(TrackSegment segment, bool end) => segment.Equipment.Catenary == Catenary.Neutral
        && _network.SegmentsAt(end ? segment.EndNode : segment.StartNode).Any(s => s.Equipment.Catenary.IsLive());

    private Dictionary<int, OverheadLine> PlanAll()
    {
        var wired = _tracks.Select(t => t.Segment).Where(IsWired).ToList();
        foreach (var segment in wired)
        {
            _supports[segment.Id] = [];
            _hangs[segment.Id] = [];
        }
        var near = new Dictionary<int, List<TrackSegment>>();
        List<TrackSegment> Near(TrackSegment segment) =>
            near.TryGetValue(segment.Id, out var found) ? found : near[segment.Id] = this.Near(segment);

        // Signals need masts at exact places, free ends nearly so. The rest makes do with what there is.
        var signals = _network.Signals.Values.Where(s => s.IsHung).GroupBy(s => s.NodeId)
            .ToDictionary(g => g.Key, g => g.Select(_network.HeadingOf).ToList());
        // So does the electric sign at either end of a neutral section, on any side.
        foreach (var segment in wired.Where(s => s.Equipment.Catenary == Catenary.Neutral))
            foreach (bool end in new[] { false, true })
                if (IsCut(segment, end))
                    signals.TryAdd(end ? segment.EndNode : segment.StartNode, []);
        var held = new HashSet<int>();
        foreach (var segment in wired)
        {
            foreach (bool end in new[] { false, true })
            {
                int node = end ? segment.EndNode : segment.StartNode;
                if (!signals.TryGetValue(node, out var headings) || !held.Add(node))
                    continue;
                float at = end ? segment.Curve.Length : 0f;
                if (!IsHeld(node, headings))
                    Set(segment, DraftAt(segment, at, Near(segment), SidesOf(segment, at, headings), FreeEndAt(segment, end)));
            }
        }

        var free = wired.ToDictionary(s => s.Id, s => (Start: IsFreeEnd(s, false), End: IsFreeEnd(s, true)));
        foreach (var segment in wired)
        {
            foreach (bool end in new[] { false, true })
            {
                if (!(end ? free[segment.Id].End : free[segment.Id].Start) || signals.ContainsKey(end ? segment.EndNode : segment.StartNode))
                    continue;
                float length = segment.Curve.Length, inset = Mathf.Min(EndInset, length / 4f);
                float at = BesideCrosswalks(segment.Curve, end ? length - inset : inset);
                int index = NearestHang(segment, at, SharedEndWithin);
                if (index < 0)
                    Set(segment, DraftAt(segment, at, Near(segment), [], end ? 1 : -1));
                else
                    Tighten(_hangs[segment.Id][index], end ? 1 : -1);
            }
        }
        // Gantries go first, so that no track gets a mast of its own right beside one, and those of the
        // longest tracks before all, so that the others find most of what they need already there.
        var lines = LinesOf(wired).OrderByDescending(l => l.Sum(t => _network.Segments[t.SegmentId].Curve.Length)).ToList();
        foreach (bool isGantry in new[] { true, false })
            foreach (var line in lines)
                foreach (var (segment, along) in PlacesOn(line))
                {
                    float at = BesideCrosswalks(segment.Curve, along);
                    if (!IsHungNear(segment, at, SpacingOf(segment.Curve) * SharedWithin) && DraftAt(segment, at, Near(segment), [], 0) is { } draft
                        && (draft.Support.HasBeam || !isGantry))
                        Set(segment, draft);
                }

        // Only now, so that no other mast takes the place of one the player does not want.
        foreach (var segment in wired)
        {
            _hangs[segment.Id].RemoveAll(h => IsBare(_network.Segments[h.Owner].Curve, h.Support));
            _supports[segment.Id].RemoveAll(x => IsBare(segment.Curve, x.Support));
        }

        return wired.ToDictionary(s => s.Id, s =>
        {
            var hangs = _hangs[s.Id].Select(h => h.Hang).OrderBy(h => h.Along).ToList();
            return new OverheadLine(s,
                free[s.Id].Start && hangs.Count > 0 ? hangs[0].Along : 0f,
                free[s.Id].End && hangs.Count > 0 ? hangs[^1].Along : s.Curve.Length,
                _supports[s.Id].Select(x => x.Support).OrderBy(x => x.Along).ToList(), hangs, IsCut(s, false), IsCut(s, true));
        });
    }

    private bool IsBare(TrackCurve owner, WireSupport support)
    {
        if (_network.BareSpots.Count == 0)
            return false;
        var middle = owner.PointAt(support.Along);
        var ahead = TrackCurve.Direction(owner.HeadingAt(support.Along));
        var right = TrackCurve.RightOf(owner.HeadingAt(support.Along));
        return _network.BareSpots.Any(spot =>
        {
            float across = (spot - middle).Dot(right);
            // Single masts change sides for signals and platforms, but remain the same mast.
            return Mathf.Abs((spot - middle).Dot(ahead)) <= BareAlong && support.Feet.Any(foot =>
                Mathf.Abs(across - foot) <= BareAcross || !support.HasBeam && Mathf.Abs(across + foot) <= BareAcross);
        });
    }

    private int FreeEndAt(TrackSegment segment, bool end) => !IsFreeEnd(segment, end) ? 0 : end ? 1 : -1;

    /// <summary>Whether another track's gantry already passes over a joint, so its signals can hang there.</summary>
    private bool IsHeld(int node, List<float> headings)
    {
        foreach (var segment in _network.Segments.Values)
        {
            if (!IsWired(segment) || (segment.StartNode != node && segment.EndNode != node))
                continue;
            float at = segment.StartNode == node ? 0f : segment.Curve.Length;
            if (_hangs[segment.Id].Any(h => h.Hang.IsFromBeam && Mathf.Abs(h.Hang.Along - at) < SharedSignalWithin))
                return true;
        }
        return false;
    }

    private int NearestHang(TrackSegment segment, float at, float within)
    {
        var hangs = _hangs[segment.Id];
        int best = -1;
        for (int i = 0; i < hangs.Count; i++)
        {
            float distance = Mathf.Abs(hangs[i].Hang.Along - at);
            if (distance > within)
                continue;
            (best, within) = (i, distance);
        }
        return best;
    }

    /// <summary>Whether something holds the wire this near, also beyond the joints of a short segment.</summary>
    private bool IsHungNear(TrackSegment segment, float at, float within)
    {
        if (NearestHang(segment, at, within) >= 0)
            return true;
        bool IsHungAhead(TrackTravel travel, float left) => left > 0f && _network.Continuations(travel).Any(next =>
        {
            var other = _network.Segments[next.SegmentId];
            return IsWired(other) && (NearestHang(other, next.Forward ? 0f : other.Curve.Length, left) >= 0 || IsHungAhead(next, left - other.Curve.Length));
        });
        return IsHungAhead(Towards(segment, true), within - (segment.Curve.Length - at)) || IsHungAhead(Towards(segment, false), within - at);
    }

    private void Set(TrackSegment owner, Draft? draft)
    {
        if (draft == null)
            return;
        _supports[owner.Id].Add((draft.Support, owner.Id));
        foreach (var (segment, hang) in draft.Hangs)
            _hangs[segment.Id].Add((hang, draft.Support, owner.Id));
    }

    /// <summary>Lets an existing gantry also keep the wire taut that ends there.</summary>
    private void Tighten((WireHang Hang, WireSupport Support, int Owner) held, int tension)
    {
        var supports = _supports[held.Owner];
        int index = supports.FindIndex(s => (s.Support.Along, s.Support.BeamFrom) == (held.Support.Along, held.Support.BeamFrom));
        if (supports[index].Support.Tension == 0)
            supports[index] = (supports[index].Support with { Tension = tension }, held.Owner);
    }

    private static float SpacingOf(TrackCurve curve) =>
        // Closer masts in curves, as real wire runs straight between them.
        curve.IsStraight ? MaxSpacing : Mathf.Min(MaxSpacing, Mathf.Sqrt(3.2f * curve.Radius));

    /// <summary>
    /// Joins segments to lines as long as one wire would be: over every joint, and straight on at
    /// switches. How many pieces the track was laid in makes no difference to where its masts stand.
    /// </summary>
    private List<List<TrackTravel>> LinesOf(List<TrackSegment> wired)
    {
        float Bend(TrackTravel travel) => _network.Segments[travel.SegmentId].Curve.Curvature * (travel.Forward ? 1f : -1f);
        TrackTravel? Straightest(TrackTravel travel) => _network.Continuations(travel).Where(t => IsWired(_network.Segments[t.SegmentId]))
            .OrderBy(t => Mathf.Abs(Bend(t) - Bend(travel))).ThenBy(t => t.SegmentId).Select(t => (TrackTravel?)t).FirstOrDefault();
        // Only if each of the two is the way straight on from the other.
        TrackTravel? Next(TrackTravel travel) => Straightest(travel) is { } next
            && Straightest(TrackNetwork.Reverse(next)) == TrackNetwork.Reverse(travel) ? next : null;

        var seen = new HashSet<int>();
        var lines = new List<List<TrackTravel>>();
        foreach (var segment in wired)
        {
            if (!seen.Add(segment.Id))
                continue;
            var line = new List<TrackTravel> { Towards(segment, false) };
            while (Next(line[^1]) is { } before && seen.Add(before.SegmentId))
                line.Add(before);
            line = line.Select(TrackNetwork.Reverse).Reverse().ToList();
            while (Next(line[^1]) is { } after && seen.Add(after.SegmentId))
                line.Add(after);
            lines.Add(line);
        }
        return lines;
    }

    /// <summary>
    /// Where a line needs more masts: evenly between those it has, and half a gap before an end where
    /// the wire of another line carries on.
    /// </summary>
    private List<(TrackSegment Segment, float Along)> PlacesOn(List<TrackTravel> line)
    {
        // Counted in gaps, as these are shorter in curves.
        var starts = new List<float>();
        var held = new List<float>();
        float length = 0f;
        foreach (var travel in line)
        {
            var curve = _network.Segments[travel.SegmentId].Curve;
            float spacing = SpacingOf(curve), from = length;
            starts.Add(from);
            held.AddRange(_hangs[travel.SegmentId].Select(h => from + (travel.Forward ? h.Hang.Along : curve.Length - h.Hang.Along) / spacing));
            length += curve.Length / spacing;
        }
        held.Sort();

        var places = new List<float>();
        if (held.Count == 0)
            places.AddRange(TrackMesher.Spread(length, 1f));
        else
        {
            // From the last mast to an end that is not one.
            IEnumerable<float> Towards(float room)
            {
                int count = Mathf.RoundToInt(room + 0.5f);
                return Enumerable.Range(1, Math.Max(0, count - 1)).Select(i => room * i / (count - 0.5f));
            }
            places.AddRange(Towards(held[0]).Select(d => held[0] - d));
            for (int i = 0; i + 1 < held.Count; i++)
            {
                int gaps = Math.Max(1, Mathf.RoundToInt(held[i + 1] - held[i]));
                places.AddRange(Enumerable.Range(1, gaps - 1).Select(k => Mathf.Lerp(held[i], held[i + 1], k / (float)gaps)));
            }
            places.AddRange(Towards(length - held[^1]).Select(d => held[^1] + d));
        }
        return places.Order().Select(place =>
        {
            int index = starts.FindLastIndex(s => s <= place);
            var segment = _network.Segments[line[index].SegmentId];
            float along = Mathf.Min((place - starts[index]) * SpacingOf(segment.Curve), segment.Curve.Length);
            return (segment, line[index].Forward ? along : segment.Curve.Length - along);
        }).ToList();
    }

    /// <summary>Moves a place along the track so that no mast stands in the way of people.</summary>
    private float BesideCrosswalks(TrackCurve curve, float at)
    {
        foreach (var crosswalk in _network.Crosswalks.Values)
        {
            var point = curve.PointAt(at);
            if (!crosswalk.Contains(point, CrosswalkMargin))
                continue;
            float passed = (point - crosswalk.From).Dot(crosswalk.Direction);
            float beside = (point - crosswalk.PointAt(passed)).Dot(TrackCurve.Direction(curve.HeadingAt(at)));
            float aside = Crosswalk.HalfWidth + CrosswalkMargin;
            float moved = at - beside + (beside >= 0f ? aside : -aside);
            if (moved < 0f || moved > curve.Length)
                moved = at - beside - (beside >= 0f ? aside : -aside);
            at = Mathf.Clamp(moved, 0f, curve.Length);
        }
        return at;
    }

    /// <summary>On which sides of a segment trains with these headings have their right: -1 is left, 1 right.</summary>
    private static List<int> SidesOf(TrackSegment segment, float at, IEnumerable<float> headings)
    {
        var ahead = TrackCurve.Direction(segment.Curve.HeadingAt(at));
        return headings.Select(h => ahead.Dot(TrackCurve.Direction(h)) >= 0f ? 1 : -1).Distinct().ToList();
    }

    /// <summary>Everything that may matter for the masts of a segment. The segment itself comes first.</summary>
    private List<TrackSegment> Near(TrackSegment segment)
    {
        var middle = segment.Curve.PointAt(segment.Curve.Length / 2f);
        float range = segment.Curve.Length / 2f + Reach + PoleOffset + OuterClearance;
        var near = new List<TrackSegment> { segment };
        foreach (var track in _tracks)
            if (track.Segment.Id != segment.Id && track.Middle.DistanceSquaredTo(middle) <= (range + track.Half) * (range + track.Half))
                near.Add(track.Segment);
        return near;
    }

    /// <param name="signalSides">Sides where a signal needs a mast beside the track, or a beam above.</param>
    private Draft? DraftAt(TrackSegment segment, float at, List<TrackSegment> near, List<int> signalSides, int tension)
    {
        var centre = segment.Curve.PointAt(at);
        float heading = segment.Curve.HeadingAt(at);
        var right = TrackCurve.RightOf(heading);
        var local = near.Where(s => s.Curve.MayBeWithin(centre, Reach + OuterClearance)).ToList();
        bool IsClear(float offset, float clearance)
        {
            var foot = centre + right * offset;
            return !local.Any(s => s.Curve.MayBeWithin(foot, clearance) &&
                s.Curve.PointAt(s.Curve.ClosestDistance(foot)).DistanceTo(foot) < clearance);
        }

        // Masts stand on platforms only where they have to, and in buildings hardly ever.
        bool IsOffPlatforms(float offset) =>
            !_network.Platforms.Values.Any(p => p.Locate(centre + right * offset, PlatformMargin) != null)
            && !_network.Buildings.Values.Any(b => b.Contains(centre + right * offset, PlatformMargin));

        var group = GroupAround(segment, at, centre, heading, local);
        var wired = group.Where(c => IsWired(c.Segment)).ToList();
        if (CountApart(wired) < GantryTracks && signalSides.Count < 2)
            foreach (int side in signalSides.Count == 1 ? signalSides : IsOffPlatforms(-PoleOffset) || !IsOffPlatforms(PoleOffset) ? [-1, 1] : [1, -1])
                if (IsClear(side * PoleOffset, PoleClearance))
                    return new Draft(new WireSupport(at, [side * PoleOffset], 0f, 0f, tension),
                        [(segment, new WireHang(at, side * PoleOffset, false))]);

        float first = wired[0].Offset, last = wired[^1].Offset;
        float? Search(float from, int side)
        {
            float? onPlatform = null;
            for (float offset = from + side * PoleOffset; Mathf.Abs(offset) <= Reach; offset += side * SearchStep)
            {
                if (!IsClear(offset, OuterClearance))
                    continue;
                if (IsOffPlatforms(offset))
                    return offset;
                onPlatform ??= offset;
                if (Mathf.Abs(offset - onPlatform.Value) > PlatformDetour)
                    break;
            }
            return onPlatform;
        }
        float? left = Search(first, -1), rightmost = Search(last, 1);
        if (left == null && rightmost == null)
            return null;
        float beamFrom = left ?? first - HangerOffset, beamTo = rightmost ?? last + HangerOffset;
        var feet = new List<float>();
        if (left != null)
            feet.Add(beamFrom);
        // Very long beams get masts between the tracks, where there is room.
        int spans = Mathf.CeilToInt((beamTo - beamFrom) / LongestBeam);
        for (int i = 1; i < spans; i++)
        {
            float ideal = Mathf.Lerp(beamFrom, beamTo, i / (float)spans);
            for (float away = 0f; away < LongestBeam / 4f; away += SearchStep)
            {
                float? found = IsClear(ideal - away, PoleClearance) ? ideal - away : IsClear(ideal + away, PoleClearance) ? ideal + away : null;
                if (found is not { } offset)
                    continue;
                feet.Add(offset);
                break;
            }
        }
        if (rightmost != null)
            feet.Add(beamTo);

        // All arms point the same way, whichever way a track was laid.
        var hangs = wired.Select(c => (c.Segment, new WireHang(c.Along,
            (TrackCurve.RightOf(c.Segment.Curve.HeadingAt(c.Along)).Dot(right) >= 0f ? -1 : 1) * HangerOffset, true))).ToList();
        return new Draft(new WireSupport(at, feet, beamFrom, beamTo, tension), hangs);
    }

    /// <summary>The tracks side by side with this one, itself included, from left to right.</summary>
    private static List<Crossing> GroupAround(TrackSegment segment, float at, Vector2 centre, float heading, List<TrackSegment> local)
    {
        var across = new List<Crossing> { new(0f, segment, at) };
        foreach (var other in local)
            // The next segment of a track already found would be the same track again.
            if (other.Id != segment.Id && CrossingOf(other, centre, heading) is { } crossing
                && !across.Any(c => Mathf.Abs(c.Offset - crossing.Offset) < 0.05f))
                across.Add(crossing);
        across.Sort((a, b) => a.Offset.CompareTo(b.Offset));
        int first = across.FindIndex(c => c.Segment.Id == segment.Id), last = first;
        while (first > 0 && across[first].Offset - across[first - 1].Offset <= MostGap)
            first--;
        while (last + 1 < across.Count && across[last + 1].Offset - across[last].Offset <= MostGap)
            last++;
        return across.GetRange(first, last - first + 1);
    }

    /// <summary>Where a track crosses the line square to a heading, if it runs much the same way.</summary>
    private static Crossing? CrossingOf(TrackSegment track, Vector2 centre, float heading)
    {
        var (ahead, right) = (TrackCurve.Direction(heading), TrackCurve.RightOf(heading));
        float offset = 0f, along = 0f;
        // The nearest point leads towards the crossing, quickly so as the tracks are nearly parallel.
        for (int i = 0; i < 8; i++)
        {
            along = track.Curve.ClosestDistance(centre + right * offset);
            var away = track.Curve.PointAt(along) - centre;
            offset = away.Dot(right);
            if (Mathf.Abs(offset) > Reach)
                return null;
            if (Mathf.Abs(away.Dot(ahead)) < 0.02f)
                return Mathf.Abs(ahead.Dot(TrackCurve.Direction(track.Curve.HeadingAt(along)))) < 0.8f ? null : new Crossing(offset, track, along);
        }
        return null;
    }

    private static int CountApart(List<Crossing> crossings)
    {
        int count = 0;
        float last = float.NegativeInfinity;
        foreach (var crossing in crossings)
        {
            if (crossing.Offset - last < LeastGap)
                continue;
            last = crossing.Offset;
            count++;
        }
        return count;
    }
}
