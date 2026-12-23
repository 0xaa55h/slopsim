using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>A platform to build, if there is no problem. What there is of it can be shown in any case.</summary>
public sealed record PlatformPlan(Platform? Platform, string? Problem)
{
    public bool IsValid => Problem == null;
}

/// <summary>What the player wants. Without a width the platform fills the room up to the next track.</summary>
public readonly record struct PlatformWish(StationStyle Style, bool HasRoof, float? Width);

/// <summary>Finds the shape of a platform along a track, from where the player began to where the mouse is.</summary>
public static class PlatformPlanner
{
    public const float MinLength = 10f;
    public const float MaxLength = 400f;

    private const float SampleStep = 3f;
    // Tracks further apart than this do not share a platform.
    private const float WidestIsland = 14f;
    private const float EvenWithin = 0.3f;

    public static float LeastWidth(StationStyle style) => style == StationStyle.Modern ? 2.4f : 1.2f;
    private static float UsualWidth(StationStyle style) => style == StationStyle.Modern ? 4f : 3f;

    /// <param name="start">A place on a track.</param>
    /// <param name="toward">Points from the track to the side where the platform is to be.</param>
    public static PlatformPlan Plan(TrackNetwork network, Vector2 start, Vector2 toward, Vector2 mouse, PlatformWish wish)
    {
        if (network.Find(start, 0.5f) is not { } position)
            return new PlatformPlan(null, "Kolej tu už není");
        var (path, segments) = Follow(network, position, mouse);
        if (path.Count == 0 || path.Sum(c => c.Length) < MinLength)
            return new PlatformPlan(null, $"Kratší než {MinLength:0} m");

        int side = toward.Dot(TrackCurve.RightOf(path[0].Heading)) >= 0f ? 1 : -1;
        var (width, isIsland, problem) = Measure(network, path, segments, side, wish);
        var platform = new Platform(0, NextNumber(network), path, side, Mathf.Max(width, 0.5f), isIsland, wish.Style, wish.HasRoof);
        const float limit = TileGrid.HalfWorldSize;
        if (Points(platform).Any(p => Mathf.Abs(p.X) > limit || Mathf.Abs(p.Y) > limit))
            problem = "Mimo mapu";
        return new PlatformPlan(platform, problem);
    }

    private static int NextNumber(TrackNetwork network)
    {
        var taken = network.Platforms.Values.Select(p => p.Number).ToHashSet();
        return Enumerable.Range(1, taken.Count + 1).First(n => !taken.Contains(n));
    }

    private static IEnumerable<Vector2> Points(Platform platform) =>
        from i in Enumerable.Range(0, 11)
        from across in new[] { 0f, platform.Width }
        select platform.PointAt(platform.Length * i / 10f, across);

    /// <summary>
    /// The way along the tracks that ends nearest to the mouse. The mouse may well be closer to
    /// another track, so only what can be reached from the start counts.
    /// </summary>
    private static (IReadOnlyList<TrackCurve> Path, HashSet<int> Segments) Follow(TrackNetwork network, TrackPosition start, Vector2 mouse)
    {
        var best = (Path: new List<TrackCurve>(), Segments: new HashSet<int>());
        float nearest = float.PositiveInfinity;
        var seen = new HashSet<TrackTravel>();
        var open = new Queue<(TrackTravel Travel, List<TrackCurve> Before, List<int> Segments, float Length)>();
        foreach (bool forward in new[] { true, false })
            open.Enqueue((new TrackTravel(start.SegmentId, forward), [], [], 0f));
        while (open.TryDequeue(out var step))
        {
            if (!seen.Add(step.Travel))
                continue;
            var curve = network.Segments[step.Travel.SegmentId].Curve;
            float from = step.Segments.Count > 0 ? 0f : step.Travel.Forward ? start.Distance : curve.Length - start.Distance;
            if (!step.Travel.Forward)
                curve = curve.Reversed();
            float to = Mathf.Min(curve.Length, from + MaxLength - step.Length);
            float along = Mathf.Clamp(curve.ClosestDistance(mouse), from, to);
            float distance = curve.PointAt(along).DistanceTo(mouse);
            var segments = step.Segments.Append(step.Travel.SegmentId).ToList();
            if (distance < nearest - 0.01f)
            {
                nearest = distance;
                best = (along - from > 0.01f ? [.. step.Before, curve.Slice(from, along)] : step.Before, segments.ToHashSet());
            }
            if (to < curve.Length)
                continue;
            List<TrackCurve> passed = curve.Length - from > 0.01f ? [.. step.Before, curve.Slice(from, curve.Length)] : step.Before;
            foreach (var next in network.Continuations(step.Travel))
                open.Enqueue((next, passed, segments, step.Length + curve.Length - from));
        }
        return best;
    }

    /// <summary>How wide it can be, and whether it reaches the edge of another track all along.</summary>
    private static (float Width, bool IsIsland, string? Problem) Measure(
        TrackNetwork network, IReadOnlyList<TrackCurve> path, HashSet<int> own, int side, PlatformWish wish)
    {
        float edge = Platform.EdgeBeside(path);
        float least = float.PositiveInfinity, most = 0f;
        bool onlyTracks = true;
        foreach (var curve in path)
        {
            int steps = Mathf.Max(1, Mathf.CeilToInt(curve.Length / SampleStep));
            for (int i = 0; i <= steps; i++)
            {
                float along = curve.Length * i / steps;
                var (room, isTrack) = RoomAt(network, curve.PointAt(along), TrackCurve.RightOf(curve.HeadingAt(along)) * side, edge, own);
                (least, most) = (Mathf.Min(least, room), Mathf.Max(most, room));
                onlyTracks &= isTrack;
            }
        }
        bool hasTrackBeside = onlyTracks && most - least < EvenWithin;
        float wanted = wish.Width ?? (hasTrackBeside ? least : UsualWidth(wish.Style));
        float width = Mathf.Min(wanted, least);
        float needed = LeastWidth(wish.Style);
        string? problem = width >= needed ? null
            : FormattableString.Invariant($"Není tu místo: {Mathf.Max(0f, width):0.0} m, nejméně {needed:0.0} m").Replace('.', ',');
        return (width, hasTrackBeside && width >= least - 0.01f, problem);
    }

    /// <summary>Metres from the edge to whatever is in the way on that side.</summary>
    private static (float Room, bool IsTrack) RoomAt(TrackNetwork network, Vector2 centre, Vector2 outward, float edge, HashSet<int> own)
    {
        const float step = 0.25f;
        var near = network.Segments.Values
            .Where(s => !own.Contains(s.Id) && s.Curve.MayBeWithin(centre, WidestIsland + 2f * edge)).Select(s => s.Curve).ToList();
        bool IsByTrack(float across)
        {
            var point = centre + outward * (edge + across);
            return near.Any(c => c.PointAt(c.ClosestDistance(point)).DistanceTo(point) < edge - 0.01f);
        }
        bool IsBuiltUp(float across)
        {
            var point = centre + outward * (edge + across);
            return network.Platforms.Values.Any(p => p.Locate(point) != null) || network.Obstacles.Any(o => o.HasPoint(point));
        }

        for (float across = 0f; across <= WidestIsland; across += step)
        {
            bool isTrack = IsByTrack(across);
            if (!isTrack && !IsBuiltUp(across))
                continue;
            if (across == 0f)
                return (0f, isTrack);
            float free = across - step, taken = across;
            for (int i = 0; i < 10; i++)
            {
                float middle = (free + taken) / 2f;
                if (isTrack ? IsByTrack(middle) : IsBuiltUp(middle))
                    taken = middle;
                else
                    free = middle;
            }
            return (free, isTrack);
        }
        return (WidestIsland, false);
    }
}
