using System;
using System.Collections.Generic;
using System.Linq;

namespace Slopsim.Tracks;

/// <summary>Segments in travel order.</summary>
public sealed record TrackPath(IReadOnlyList<TrackTravel> Travels, float Length);

/// <summary>Finds the shortest way through the network without reversing.</summary>
public static class PathFinder
{
    /// <summary>From one place to another, setting off in the given direction. Null if there is no way.</summary>
    public static TrackPath? Between(TrackNetwork network, TrackPosition from, bool forward, TrackPosition to)
    {
        var start = new TrackTravel(from.SegmentId, forward);
        float Along(TrackTravel travel, float distance) =>
            travel.Forward ? distance : network.Segments[travel.SegmentId].Curve.Length - distance;

        float left = network.Segments[from.SegmentId].Curve.Length - Along(start, from.Distance);
        if (from.SegmentId == to.SegmentId && Along(start, to.Distance) >= Along(start, from.Distance))
            return new TrackPath([start], Along(start, to.Distance) - Along(start, from.Distance));

        // The last segment is only travelled up to the destination.
        var path = Search(network, network.Continuations(start), t => t.SegmentId == to.SegmentId, _ => false,
            t => Along(t, to.Distance));
        return path == null ? null : new TrackPath([start, .. path.Travels], left + path.Length);
    }

    /// <summary>From any of the first segments to one that satisfies the goal, avoiding blocked ones.</summary>
    public static TrackPath? Search(
        TrackNetwork network, IEnumerable<TrackTravel> first, Func<TrackTravel, bool> isGoal,
        Func<TrackTravel, bool> isBlocked, Func<TrackTravel, float>? goalLength = null)
    {
        // Goals are queued a second time with their final length, so the shortest is found first.
        var queue = new PriorityQueue<(TrackTravel Travel, bool Finished), float>();
        var best = new Dictionary<TrackTravel, float>();
        var previous = new Dictionary<TrackTravel, TrackTravel>();

        void Enqueue(TrackTravel travel, float before, TrackTravel? from)
        {
            if (isBlocked(travel) || (best.TryGetValue(travel, out float known) && known <= before))
                return;
            best[travel] = before;
            if (from is { } origin)
                previous[travel] = origin;
            queue.Enqueue((travel, false), before);
        }

        foreach (var travel in first)
            Enqueue(travel, 0f, null);
        while (queue.TryDequeue(out var entry, out float distance))
        {
            var travel = entry.Travel;
            if (entry.Finished)
            {
                var travels = new List<TrackTravel> { travel };
                while (previous.TryGetValue(travels[^1], out var before))
                    travels.Add(before);
                travels.Reverse();
                return new TrackPath(travels, distance);
            }
            if (distance > best[travel])
                continue;
            float length = network.Segments[travel.SegmentId].Curve.Length;
            if (isGoal(travel))
                queue.Enqueue((travel, true), distance + (goalLength?.Invoke(travel) ?? length));
            foreach (var next in network.Continuations(travel).ToList())
                Enqueue(next, distance + length, travel);
        }
        return null;
    }
}
