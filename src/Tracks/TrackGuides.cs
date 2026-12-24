using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Tracks;

/// <summary>
/// A line beside existing track. <paramref name="Offset"/> is in metres to the right of the
/// reference segment, seen from its start.
/// </summary>
public sealed record TrackGuide(TrackPosition Reference, float Offset);

/// <summary>Helps new track line up with existing track.</summary>
public static class TrackGuides
{
    private const float OnLine = 0.1f;
    // Ends are what the player most often aims for.
    private const float NodeAdvantage = 1f;
    private const float PlatformAdvantage = 0.5f;
    private const float DirectionRange = 300f;
    private static readonly float DirectionSnap = Mathf.DegToRad(2.5f);

    /// <summary>The nearest of a joint, a track, or a place beside a track at the given spacing.</summary>
    public static TrackAnchor Snap(TrackNetwork network, Vector2 point, float range, float spacing)
    {
        var best = TrackAnchor.Free(point);
        float bestDistance = range;

        foreach (var node in network.Nodes.Values)
        {
            float distance = node.Position.DistanceTo(point);
            if (distance > range || distance - NodeAdvantage >= bestDistance)
                continue;
            bestDistance = distance - NodeAdvantage;
            best = network.AnchorAt(node);
        }
        foreach (var segment in network.Segments.Values)
        {
            var curve = segment.Curve;
            if (!curve.MayBeWithin(point, spacing + range))
                continue;
            float along = curve.ClosestDistance(point);
            var foot = curve.PointAt(along);
            float distance = foot.DistanceTo(point);
            if (distance < bestDistance)
            {
                bestDistance = distance;
                best = network.AnchorAt(foot, 0.01f);
            }

            float heading = curve.HeadingAt(along);
            var right = TrackCurve.RightOf(heading);
            float offset = (point - foot).Dot(right) >= 0f ? spacing : -spacing;
            var beside = foot + right * offset;
            distance = beside.DistanceTo(point);
            // Where a track already lies beside, that one is found on its own.
            if (distance >= bestDistance || network.Find(beside, 1f) != null)
                continue;
            bestDistance = distance;
            best = new TrackAnchor(beside, [heading, heading + Mathf.Pi],
                Guide: new TrackGuide(new TrackPosition(segment.Id, along), offset));
        }
        // Along the back of a platform, so that trains stop at both of its edges.
        foreach (var platform in network.Platforms.Values)
        {
            if (platform.Widths != null || platform.Locate(point, platform.Edge + range) is not { } at || at.Along < 0f || at.Along > platform.Length)
                continue;
            float across = platform.Width + platform.Edge;
            var beside = platform.PointAt(at.Along, across);
            float distance = beside.DistanceTo(point);
            if (distance - PlatformAdvantage >= bestDistance || network.Find(beside, 1f) != null
                || network.Find(platform.PointAt(at.Along, -platform.Edge), OnLine) is not { } reference)
                continue;
            bestDistance = distance - PlatformAdvantage;
            var curve = network.Segments[reference.SegmentId].Curve;
            float heading = curve.HeadingAt(reference.Distance);
            float offset = (beside - curve.PointAt(reference.Distance)).Dot(TrackCurve.RightOf(heading));
            best = new TrackAnchor(beside, [heading, heading + Mathf.Pi], Guide: new TrackGuide(reference, offset));
        }
        return best;
    }

    /// <summary>
    /// Track from one anchor to the other that keeps its distance from the guiding track all the
    /// way. Null if they are not on one line beside connected track.
    /// </summary>
    public static IReadOnlyList<TrackCurve>? Follow(TrackNetwork network, TrackAnchor start, TrackAnchor end)
    {
        if (end.Guide is { } endGuide)
            return Follow(network, start.Position, endGuide);
        if (start.Guide is { } startGuide && Follow(network, end.Position, startGuide) is { } backwards)
            return backwards.Reverse().Select(c => c.Reversed()).ToList();
        return null;
    }

    /// <summary>Turns a free straight parallel or square to track nearby, if it nearly is.</summary>
    public static Vector2 AlignEnd(TrackNetwork network, Vector2 start, Vector2 end)
    {
        float wanted = (end - start).Angle();
        float? best = null;
        float bestTurn = DirectionSnap;
        foreach (var point in new[] { start, end })
        {
            if (network.Find(point, DirectionRange) is not { } near)
                continue;
            float heading = network.Segments[near.SegmentId].Curve.HeadingAt(near.Distance);
            float turn = Mathf.Wrap(wanted - heading, -Mathf.Pi / 4f, Mathf.Pi / 4f);
            if (Mathf.Abs(turn) >= bestTurn)
                continue;
            bestTurn = Mathf.Abs(turn);
            best = wanted - turn;
        }
        if (best is not { } aligned)
            return end;
        var direction = TrackCurve.Direction(aligned);
        return start + direction * (end - start).Dot(direction);
    }

    private static IReadOnlyList<TrackCurve>? Follow(TrackNetwork network, Vector2 from, TrackGuide to)
    {
        TrackPath? best = null;
        float bestOffset = 0f;
        TrackPosition bestFoot = default;
        foreach (var segment in network.Segments.Values)
        {
            var curve = segment.Curve;
            float reach = Mathf.Abs(to.Offset) + OnLine;
            if (!curve.MayBeWithin(from, reach))
                continue;
            var foot = new TrackPosition(segment.Id, curve.ClosestDistance(from));
            var away = from - curve.PointAt(foot.Distance);
            float side = away.Dot(TrackCurve.RightOf(curve.HeadingAt(foot.Distance)));
            if (Mathf.Abs(Mathf.Abs(side) - Mathf.Abs(to.Offset)) > OnLine || away.Length() > reach)
                continue;

            foreach (bool forward in new[] { true, false })
            {
                if (PathFinder.Between(network, foot, forward, to.Reference) is not { } path)
                    continue;
                // Offsets are seen from the segments; compare them as seen when travelling.
                float offset = forward ? side : -side;
                float atEnd = path.Travels[^1].Forward ? to.Offset : -to.Offset;
                if (Mathf.Abs(offset - atEnd) > OnLine || (best != null && path.Length >= best.Length))
                    continue;
                (best, bestOffset, bestFoot) = (path, atEnd, foot);
            }
        }
        if (best == null)
            return null;

        var curves = new List<TrackCurve>();
        for (int i = 0; i < best.Travels.Count; i++)
        {
            var travel = best.Travels[i];
            var whole = network.Segments[travel.SegmentId].Curve;
            float Along(float distance) => travel.Forward ? distance : whole.Length - distance;
            var way = travel.Forward ? whole : whole.Reversed();
            float first = i == 0 ? Along(bestFoot.Distance) : 0f;
            float last = i == best.Travels.Count - 1 ? Along(to.Reference.Distance) : way.Length;
            if (last - first < 0.01f)
                continue;
            if (way.Slice(first, last).Offset(bestOffset) is not { } beside)
                return null;
            curves.Add(beside);
        }
        return curves.Count == 0 ? null : curves;
    }
}
