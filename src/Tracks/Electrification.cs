using System;
using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Tracks;

/// <summary>Track to refit, or why it cannot be done.</summary>
public sealed record RefitPlan(IReadOnlyList<RefitPart> Parts, string? Problem)
{
    public bool IsValid => Problem == null;
    public float Length => Parts.Sum(p => p.To - p.From);
}

/// <summary>
/// Keeps 3 kV and 25 kV apart. Wires of both must never meet at a joint; there has to be a neutral
/// section between them, which has no switch, platform or main signal in it.
/// </summary>
public static class Electrification
{
    /// <summary>Longer than any locomotive, so that none bridges it.</summary>
    public const float LeastNeutral = 60f;
    public const float UsualNeutral = 100f;
    /// <summary>Metres trains get to gain speed before they have to coast.</summary>
    public const float RunUp = 60f;

    private const float Step = 2f;
    // No shorter piece of track is left over beside a neutral section.
    private const float LeastRest = 3f;
    // Beside the track, on any platform there.
    private const float BesideTrack = 2.3f;

    private const string Clash = "3 kV a 25 kV se nesmí dotýkat, patří mezi ně neutrální úsek";

    /// <summary>
    /// Works out what refitting changes. A new voltage spreads along the wire up to the next neutral
    /// section, and a neutral section takes a short piece around the place.
    /// </summary>
    public static RefitPlan Plan(TrackNetwork network, TrackPosition at, TrackEquipment wanted)
    {
        bool isNeutral = IsNeutral(network, at.SegmentId);
        if (wanted.Catenary == Catenary.Neutral && !isNeutral)
            return PlanNeutral(network, at);

        var stretch = network.StretchAt(at.SegmentId);
        // Beyond a neutral section, or beside one, the wire stays as it is.
        var zone = new HashSet<int> { at.SegmentId };
        var open = new Queue<int>(zone);
        while (open.TryDequeue(out int id))
            foreach (int next in NeighboursOf(network, id))
                if (stretch.Contains(next) && IsNeutral(network, next) == isNeutral && zone.Add(next))
                    open.Enqueue(next);
        var parts = stretch.ToDictionary(id => id,
            id => zone.Contains(id) ? wanted : wanted with { Catenary = network.Segments[id].Equipment.Catenary });

        string? problem = null;
        if (wanted.Catenary.IsLive())
        {
            var other = Other(wanted.Catenary);
            bool isChange = zone.Any(id => network.Segments[id].Equipment.Catenary == other);
            open = new Queue<int>(zone);
            while (open.TryDequeue(out int id))
                foreach (int next in NeighboursOf(network, id))
                {
                    var equipment = parts.TryGetValue(next, out var changed) ? changed : network.Segments[next].Equipment;
                    if (equipment.Catenary != other)
                        continue;
                    if (!isChange)
                        problem = Clash;
                    parts[next] = equipment with { Catenary = wanted.Catenary };
                    open.Enqueue(next);
                }
        }
        return new RefitPlan(parts.Select(p => new RefitPart(p.Key, 0f, network.Segments[p.Key].Curve.Length, p.Value)).ToList(), problem);
    }

    /// <summary>Why new track with this wire cannot be joined to what is there, or null if it can.</summary>
    public static string? FindProblem(TrackNetwork network, IEnumerable<TrackJob> jobs, Catenary wire)
    {
        foreach (var job in jobs)
        {
            var joined = new List<int>();
            foreach (var anchor in new[] { job.Start, job.End })
            {
                if (IsInsideNeutral(network, anchor))
                    return "V neutrálním úseku nesmí být výhybka";
                joined.AddRange(TouchedBy(network, anchor));
            }
            var wires = joined.Select(id => network.Segments[id].Equipment.Catenary).ToHashSet();
            if (wire.IsLive() && wires.Contains(Other(wire)))
                return Clash;
            if (wire == Catenary.Neutral && !wires.Contains(Catenary.Neutral) && job.Curves.Sum(c => c.Length) is > 0f and < LeastNeutral)
                return $"Neutrální úsek musí mít aspoň {LeastNeutral:0} m";
        }
        return null;
    }

    /// <summary>Whether a place is in a neutral section, not just at its end.</summary>
    public static bool IsInsideNeutral(TrackNetwork network, TrackAnchor anchor) => anchor.SegmentId is { } id
        ? IsNeutral(network, id)
        : anchor.NodeId is { } node && network.SegmentsAt(node) is { Count: > 1 } around && around.All(s => s.Equipment.Catenary == Catenary.Neutral);

    private static IEnumerable<int> TouchedBy(TrackNetwork network, TrackAnchor anchor) => anchor.SegmentId is { } id
        ? [id] : anchor.NodeId is { } node ? network.SegmentsAt(node).Select(s => s.Id) : [];

    private static RefitPlan PlanNeutral(TrackNetwork network, TrackPosition at)
    {
        if (!network.Segments[at.SegmentId].Equipment.Catenary.IsLive())
            return new RefitPlan([], "Neutrální úsek patří do troleje, tady žádná není");
        float ahead = RoomFrom(network, at, true), behind = RoomFrom(network, at, false);
        if (ahead + behind < LeastNeutral)
            return new RefitPlan([], $"Neutrální úsek se sem nevejde: {LeastNeutral:0} m bez výhybky a nástupiště, od návěstidel ještě {RunUp:0} m na rozjezd");
        // In the middle if there is room, otherwise moved a little.
        float length = Mathf.Min(UsualNeutral, ahead + behind);
        float forward = Mathf.Clamp(length / 2f, length - behind, ahead);

        var parts = new Dictionary<int, (float From, float To)>();
        foreach (var (isForward, metres) in new[] { (true, forward), (false, length - forward) })
        {
            float left = metres;
            var travel = new TrackTravel(at.SegmentId, isForward);
            float from = at.Distance;
            while (true)
            {
                float whole = network.Segments[travel.SegmentId].Curve.Length;
                float end = travel.Forward ? Mathf.Min(whole, from + left) : Mathf.Max(0f, from - left);
                left -= Mathf.Abs(end - from);
                if (whole - end < LeastRest)
                    end = travel.Forward ? whole : end;
                if (end < LeastRest)
                    end = travel.Forward ? end : 0f;
                var (low, high) = (Mathf.Min(from, end), Mathf.Max(from, end));
                parts[travel.SegmentId] = parts.TryGetValue(travel.SegmentId, out var known)
                    ? (Mathf.Min(known.From, low), Mathf.Max(known.To, high)) : (low, high);
                if (left < LeastRest || network.Continuations(travel).ToList() is not [var next])
                    break;
                travel = next;
                from = travel.Forward ? 0f : network.Segments[travel.SegmentId].Curve.Length;
            }
        }
        return new RefitPlan(parts.Where(p => p.Value.To > p.Value.From).Select(p => new RefitPart(p.Key, p.Value.From, p.Value.To,
            network.Segments[p.Key].Equipment with { Catenary = Catenary.Neutral })).ToList(), null);
    }

    /// <summary>Metres a neutral section may reach in one direction, no more than it needs. Negative if the place itself is too near a signal.</summary>
    private static float RoomFrom(TrackNetwork network, TrackPosition at, bool forward)
    {
        float room = 0f;
        var travel = new TrackTravel(at.SegmentId, forward);
        float along = forward ? at.Distance : network.Segments[at.SegmentId].Curve.Length - at.Distance;
        while (true)
        {
            var curve = network.Segments[travel.SegmentId].Curve;
            for (; along < curve.Length; along += Step)
            {
                if (HasPlatformBeside(network, curve, travel.Forward ? along : curve.Length - along))
                    return Mathf.Max(0f, room - Step);
                if (room >= UsualNeutral + RunUp)
                    return UsualNeutral;
                room += Mathf.Min(Step, curve.Length - along);
            }
            // Signals for both directions: trains also wait at the one that is passed the other way.
            var node = network.NodeAtEnd(travel);
            if (network.Signals.Values.Any(s => s.NodeId == node.Id && s.IsMain))
                return room < RunUp ? float.NegativeInfinity : Mathf.Min(UsualNeutral, room - RunUp);
            if (network.SegmentsAt(node.Id).Count != 2 || network.Continuations(travel).ToList() is not [var next]
                || !network.Segments[next.SegmentId].Equipment.Catenary.IsLive())
                return Mathf.Min(UsualNeutral, room);
            travel = next;
            along = 0f;
        }
    }

    private static bool HasPlatformBeside(TrackNetwork network, TrackCurve curve, float along)
    {
        if (network.Platforms.Count == 0)
            return false;
        var point = curve.PointAt(along);
        var right = TrackCurve.RightOf(curve.HeadingAt(along)) * BesideTrack;
        return network.Platforms.Values.Any(p => p.Locate(point + right) != null || p.Locate(point - right) != null);
    }

    private static bool IsNeutral(TrackNetwork network, int segmentId) => network.Segments[segmentId].Equipment.Catenary == Catenary.Neutral;

    private static Catenary Other(Catenary live) => live == Catenary.Dc3kV ? Catenary.Ac25kV : Catenary.Dc3kV;

    private static IEnumerable<int> NeighboursOf(TrackNetwork network, int segmentId)
    {
        var segment = network.Segments[segmentId];
        return network.SegmentsAt(segment.StartNode).Concat(network.SegmentsAt(segment.EndNode)).Select(s => s.Id).Where(id => id != segmentId);
    }
}
