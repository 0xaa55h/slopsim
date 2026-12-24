using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;

namespace Slopsim.Tracks;

/// <summary>A connection between two parallel tracks. Without a job there is nothing to show.</summary>
public sealed record Crossover(TrackJob? Job, TrackEquipment Equipment, string? Problem)
{
    public bool IsValid => Problem == null;
    public float Length => Job?.Curves.Sum(c => c.Length) ?? 0f;
    /// <summary>What signals show for a route over it, in km/h.</summary>
    public int Speed => Job == null ? 0 : SignalAspect.SpeedForRadius(Job.Curves.Min(c => c.Radius));
}

/// <summary>Joins two parallel tracks with a pair of switches and an S-curve between them.</summary>
public static class CrossoverPlanner
{
    /// <summary>Speeds to choose from, each with a radius that allows it with a little to spare.</summary>
    public static readonly (int Speed, float Radius)[] Choices = [(40, 195f), (60, 440f), (80, 780f)];

    private const float PickRange = 8f;
    private const float MaxSpacing = 15f;
    private const float JointSnap = 0.5f;
    private static readonly float MaxAngle = Mathf.DegToRad(0.5f);

    /// <summary>
    /// Plans a crossover centred on a point beside or between two parallel tracks.
    /// <paramref name="flipped"/> picks the other diagonal.
    /// </summary>
    public static Crossover Plan(TrackNetwork network, Vector2 point, float radius, bool flipped)
    {
        if (network.Find(point, PickRange) is not { } near || Neighbour(network, near, point) is not { } other)
            return new Crossover(null, default, "Ukaž mezi dvě rovnoběžné koleje");

        // The same diagonal whichever of the two tracks the mouse is nearer to.
        var (first, second) = (near, other);
        float heading = Eastward(HeadingAt(network, first));
        float gap = (PointAt(network, second) - PointAt(network, first)).Dot(TrackCurve.RightOf(heading));
        if (gap < 0f != flipped)
            (first, second) = (second, first);

        // Beside a bend the crossover curves relative to it, so it has less curvature to spare.
        float bend = new[] { first, second }.Max(p => Mathf.Abs(network.Segments[p.SegmentId].Curve.Curvature));
        float spare = 1f / radius - bend;
        if (spare <= 0f)
            return new Crossover(null, default, "Koleje jsou tu na tuhle rychlost moc v oblouku");
        float relativeRadius = 1f / spare;
        float reach = relativeRadius * Mathf.Sin(Mathf.Acos(1f - Mathf.Min(1f, Mathf.Abs(gap) / (2f * relativeRadius))));

        var passed = new HashSet<int>();
        bool firstForward = Mathf.Cos(HeadingAt(network, first) - heading) > 0f;
        bool secondForward = Mathf.Cos(HeadingAt(network, second) - heading) > 0f;
        string? problem = null;
        var from = Walk(network, first, !firstForward, reach, passed, ref problem);
        Walk(network, first, firstForward, reach, passed, ref problem);
        Walk(network, second, !secondForward, reach, passed, ref problem);
        var to = Walk(network, second, secondForward, reach, passed, ref problem);
        if (problem != null)
            return new Crossover(null, default, problem);

        var start = AnchorFor(network, from, heading);
        var end = AnchorFor(network, to, heading + Mathf.Pi);
        if (start == null || end == null)
            return new Crossover(null, default, "Tady už je výhybka nebo návěstidlo");

        var curves = TrackPlanner.TwoArcs(start.Position, start.Headings[0], end.Position, end.Headings[0] + Mathf.Pi);
        if (curves.Count == 0)
            return new Crossover(null, default, "Takový oblouk nejde položit");
        problem = TrackPlanner.FindProblem(network, start, end, curves)
            ?? (FoulsOthers(network, curves, passed) ? "Příliš blízko jiné koleje" : null);
        return new Crossover(new TrackJob(start, end, curves), SharedEquipment(network, first, second), problem);
    }

    /// <summary>The nearest parallel track, preferably on the side the point lies.</summary>
    private static TrackPosition? Neighbour(TrackNetwork network, TrackPosition near, Vector2 point)
    {
        var foot = PointAt(network, near);
        float heading = HeadingAt(network, near);
        var right = TrackCurve.RightOf(heading);
        float wanted = (point - foot).Dot(right);

        var candidates = new List<(TrackPosition Position, float Side)>();
        foreach (var segment in network.Segments.Values)
        {
            if (segment.Id == near.SegmentId || !segment.Curve.MayBeWithin(foot, MaxSpacing))
                continue;
            var position = new TrackPosition(segment.Id, segment.Curve.ClosestDistance(foot));
            var offset = PointAt(network, position) - foot;
            float side = offset.Dot(right);
            bool parallel = Mathf.Abs(Mathf.Sin(HeadingAt(network, position) - heading)) < Mathf.Sin(MaxAngle);
            bool abreast = Mathf.Abs(offset.Dot(TrackCurve.Direction(heading))) < 0.2f;
            if (parallel && abreast && Mathf.Abs(side) >= TrackPlanner.Clearance && Mathf.Abs(side) <= MaxSpacing)
                candidates.Add((position, side));
        }
        return candidates.Count == 0 ? null
            : candidates.OrderBy(c => c.Side * wanted < 0f).ThenBy(c => Mathf.Abs(c.Side)).First().Position;
    }

    /// <summary>Follows a track for some metres. Track that ends or has a switch before that is a problem.</summary>
    private static TrackPosition Walk(
        TrackNetwork network, TrackPosition from, bool forward, float metres, HashSet<int> passed, ref string? problem)
    {
        var travel = new TrackTravel(from.SegmentId, forward);
        float at = from.Distance;
        while (true)
        {
            passed.Add(travel.SegmentId);
            float length = network.Segments[travel.SegmentId].Curve.Length;
            float left = travel.Forward ? length - at : at;
            if (metres <= left)
                return new TrackPosition(travel.SegmentId, travel.Forward ? at + metres : at - metres);
            // Ending exactly at a joint may miss it by a rounding error.
            if (metres - left < JointSnap)
                return new TrackPosition(travel.SegmentId, travel.Forward ? length : 0f);

            var next = network.Continuations(travel).ToList();
            if (next.Count != 1 || network.Continuations(TrackNetwork.Reverse(next[0])).Count() != 1)
            {
                problem ??= next.Count == 0 ? "Koleje jsou tu na spojku moc krátké" : "V cestě je jiná výhybka";
                return from;
            }
            metres -= left;
            travel = next[0];
            at = travel.Forward ? 0f : network.Segments[travel.SegmentId].Curve.Length;
        }
    }

    /// <summary>Where a switch leaves the track with roughly this heading, or null if none can.</summary>
    private static TrackAnchor? AnchorFor(TrackNetwork network, TrackPosition position, float heading)
    {
        var anchor = network.AnchorAt(PointAt(network, position), JointSnap);
        foreach (float possible in anchor.Headings)
            if (Mathf.Cos(possible - heading) > 0f)
                return anchor with { Headings = [possible] };
        return null;
    }

    /// <summary>The usual check is lenient near switches, so look at the middle part on its own.</summary>
    private static bool FoulsOthers(TrackNetwork network, IReadOnlyList<TrackCurve> curves, HashSet<int> joined)
    {
        var middle = new[] { 0.5f, 0.75f, 1f }.Select(t => curves[0].PointAt(curves[0].Length * t))
            .Concat(new[] { 0.25f, 0.5f }.Select(t => curves[^1].PointAt(curves[^1].Length * t))).ToList();
        return network.Segments.Values.Any(s => !joined.Contains(s.Id) && middle.Any(p =>
            s.Curve.MayBeWithin(p, TrackPlanner.Clearance) &&
            s.Curve.PointAt(s.Curve.ClosestDistance(p)).DistanceTo(p) < TrackPlanner.Clearance));
    }

    /// <summary>Looks like the first track, but has only the wiring that both have, so it never joins two voltages.</summary>
    private static TrackEquipment SharedEquipment(TrackNetwork network, TrackPosition first, TrackPosition second)
    {
        var a = network.Segments[first.SegmentId].Equipment;
        var b = network.Segments[second.SegmentId].Equipment;
        return a with { Catenary = a.Catenary == b.Catenary ? a.Catenary : Catenary.None, Etcs = a.Etcs && b.Etcs };
    }

    private static float Eastward(float heading)
    {
        var direction = TrackCurve.Direction(heading);
        bool back = Mathf.Abs(direction.X) > 0.01f ? direction.X < 0f : direction.Y < 0f;
        return back ? heading + Mathf.Pi : heading;
    }

    private static Vector2 PointAt(TrackNetwork network, TrackPosition position) =>
        network.Segments[position.SegmentId].Curve.PointAt(position.Distance);

    private static float HeadingAt(TrackNetwork network, TrackPosition position) =>
        network.Segments[position.SegmentId].Curve.HeadingAt(position.Distance);
}
