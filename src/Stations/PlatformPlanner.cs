using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>A platform to build, if there is no problem. What there is of it can be shown in any case.</summary>
/// <param name="IsIsland">It lies between two tracks, with an edge along both.</param>
public sealed record PlatformPlan(Platform? Platform, string? Problem, bool IsIsland = false)
{
    public bool IsValid => Problem == null;
}

/// <summary>What the player wants. The width is for platforms beside one track; between two they fill the room.</summary>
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
    // Sine of the angle within which two tracks run side by side.
    private const float ParallelWithin = 0.03f;
    // Metres it may get wider for every metre along.
    private const float MostTaper = 0.2f;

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
        var (widths, isIsland) = Measure(network, path, segments, side, wish);
        float width = widths.Min(), needed = LeastWidth(wish.Style);
        string? problem = width >= needed ? null
            : FormattableString.Invariant($"Není tu místo: {Mathf.Max(0f, width):0.0} m, nejméně {needed:0.0} m").Replace('.', ',');
        bool isEven = widths.Max() - width < EvenWithin || problem != null;
        var platform = new Platform(0, 1, path, side, Mathf.Max(width, 0.5f), wish.Style, wish.HasRoof, isEven ? null : widths);
        if (NamedStation.Near(network, NamedStation.PointsOf(platform)) is { } station)
            platform = platform with { StationId = station.Id, Number = NextNumber(network, station.Id) };
        const float limit = TileGrid.HalfWorldSize;
        if (Points(platform).Any(p => Mathf.Abs(p.X) > limit || Mathf.Abs(p.Y) > limit))
            problem = "Mimo mapu";
        // Trains would have no power there to set off again.
        if (segments.Select(id => network.Segments[id]).Where(s => s.Equipment.Catenary == Catenary.Neutral).Any(s => IsAlong(path, s.Curve)))
            problem = "Nástupiště nesmí být u neutrálního úseku";
        return new PlatformPlan(platform, problem, isIsland);
    }

    private static bool IsAlong(IReadOnlyList<TrackCurve> path, TrackCurve track) => path.SelectMany(c => Enumerable.Range(0, 11).Select(i => c.PointAt(c.Length * i / 10f)))
        .Any(p => track.ClosestDistance(p) is var along && along > 0.5f && along < track.Length - 0.5f && track.PointAt(along).DistanceTo(p) < 0.1f);

    private static int NextNumber(TrackNetwork network, int station)
    {
        var taken = network.Platforms.Values.Where(p => p.StationId == station).Select(p => p.Number).ToHashSet();
        return Enumerable.Range(1, taken.Count + 1).First(n => !taken.Contains(n));
    }

    private static IEnumerable<Vector2> Points(Platform platform) =>
        from i in Enumerable.Range(0, 11)
        let along = platform.Length * i / 10f
        from across in new[] { 0f, platform.WidthAt(along) }
        select platform.PointAt(along, across);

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

    /// <summary>
    /// Its width at even steps, and whether it lies between two tracks. There it reaches both, also
    /// where one of them comes nearer; where the other one leads away it stays as wide as it was.
    /// </summary>
    private static (IReadOnlyList<float> Widths, bool IsIsland) Measure(
        TrackNetwork network, IReadOnlyList<TrackCurve> path, HashSet<int> own, int side, PlatformWish wish)
    {
        float edge = Platform.EdgeBeside(path), length = path.Sum(c => c.Length);
        int steps = Mathf.Max(1, Mathf.CeilToInt(length / SampleStep));
        // Only its line along the track matters here.
        var line = new Platform(0, 0, path, side, 1f, wish.Style, false);
        var rooms = new List<(float Room, bool IsTrack, bool IsParallel)>();
        for (int i = 0; i <= steps; i++)
        {
            var (curve, along) = line.CurveAt(length * i / steps);
            float heading = curve.HeadingAt(along);
            var outward = TrackCurve.RightOf(heading) * side;
            var (room, isTrack) = RoomAt(network, curve.PointAt(along), outward, edge, own);
            bool isParallel = isTrack && network.Find(curve.PointAt(along) + outward * (2f * edge + room), edge) is { } beside
                && Mathf.Abs(Mathf.Sin(network.Segments[beside.SegmentId].Curve.HeadingAt(beside.Distance) - heading)) < ParallelWithin;
            rooms.Add((room, isTrack, isParallel));
        }
        // A single place may be parallel by chance, as in the middle of a bend.
        bool isIsland = rooms.Count(r => r.IsParallel) >= rooms.Count / 4f;
        float most = isIsland ? rooms.Where(r => r.IsParallel).Max(r => r.Room) : wish.Width ?? UsualWidth(wish.Style);
        var widths = rooms.Select(r => Mathf.Min(r.Room, most)).ToArray();
        if (!isIsland)
            return (Enumerable.Repeat(widths.Min(), 2).ToList(), false);
        float taper = MostTaper * length / steps;
        for (int i = 1; i < widths.Length; i++)
            widths[i] = Mathf.Min(widths[i], widths[i - 1] + taper);
        for (int i = widths.Length - 2; i >= 0; i--)
            widths[i] = Mathf.Min(widths[i], widths[i + 1] + taper);
        return (widths, true);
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
            return network.Platforms.Values.Any(p => p.Locate(point) != null) || network.Buildings.Values.Any(b => b.Contains(point)) || network.Obstacles.Any(o => o.HasPoint(point));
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
