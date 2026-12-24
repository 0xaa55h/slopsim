using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Tracks;

/// <summary>Curves for a new track. It can be built only if there is no problem.</summary>
public sealed record TrackPlan(IReadOnlyList<TrackCurve> Curves, string? Problem)
{
    public bool IsValid => Problem == null;
    public float Length => Curves.Sum(c => c.Length);
    public float MinRadius => Curves.Count == 0 ? 0f : Curves.Min(c => c.Radius);
}

/// <summary>Several parallel tracks laid together. The first is the one the player aims.</summary>
public sealed record TrackBundle(IReadOnlyList<TrackJob> Jobs, TrackPlan Main, string? Problem)
{
    public bool IsValid => Problem == null;
}

/// <summary>Finds a smooth track between two anchors and checks that it fits.</summary>
public static class TrackPlanner
{
    public const float MinRadius = 190f;
    public const float MinLength = 10f;
    /// <summary>Least distance between the centres of separate tracks.</summary>
    public const float Clearance = 3.5f;
    // A little less than where platforms have their edge.
    private const float PlatformClearance = 1.6f;
    private const float BuildingClearance = 3f;

    // Tracks sharing a joint start out on top of each other; let them part within this length.
    private const float PartingLength = 100f;
    private const float MinMiddleGap = 1.4f;
    private const float RadiusTolerance = 0.01f;
    private static readonly float StraightSnap = Mathf.DegToRad(1f);

    /// <summary>
    /// Plans a track with others beside it. They lie to the right of travel, or to the left if
    /// the spacing is negative, and join tracks that already end there.
    /// </summary>
    public static TrackBundle PlanBundle(
        TrackNetwork network, TrackAnchor start, TrackAnchor end, int count, float spacing, bool align = true)
    {
        var main = Plan(network, start, end, align);
        var jobs = new List<TrackJob> { new(start, end, main.Curves) };
        string? problem = main.Problem;
        for (int i = 1; i < count && main.Curves.Count > 0; i++)
        {
            var beside = main.Curves.Select(c => c.Offset(i * spacing)).ToList();
            if (beside.Any(c => c == null))
            {
                problem ??= "Vnitřní kolej by měla příliš ostrý oblouk";
                break;
            }
            var curves = beside.Select(c => c!.Value).ToList();
            var from = JoinAt(network, curves[0].Start, curves[0].Heading);
            var to = JoinAt(network, curves[^1].End, curves[^1].EndHeading + Mathf.Pi);
            jobs.Add(new TrackJob(from, to, curves));
            problem ??= FindProblem(network, from, to, curves);
        }
        return new TrackBundle(jobs, main, problem);
    }

    /// <summary>A joint at exactly this place that a track leaving with this heading can continue, or free ground.</summary>
    private static TrackAnchor JoinAt(TrackNetwork network, Vector2 position, float heading)
    {
        var anchor = network.AnchorAt(position, 0.1f);
        return anchor.NodeId != null && anchor.Headings.Any(h => Mathf.Cos(h - heading) > 0.9999f)
            ? anchor : TrackAnchor.Free(position);
    }

    public static TrackPlan Plan(TrackNetwork network, TrackAnchor start, TrackAnchor end, bool align = true)
    {
        if ((start.IsAttached && start.Headings.Count == 0) || (end.IsAttached && end.Headings.Count == 0))
            return Impossible(start, end, "Tady už je výhybka nebo návěstidlo");
        if (start.Position.DistanceTo(end.Position) < MinLength)
            return Impossible(start, end, $"Kratší než {MinLength:0} m");

        // Beside other track, keeping the distance beats any shorter way.
        if (TrackGuides.Follow(network, start, end) is { } parallel)
            return new TrackPlan(parallel, FindProblem(network, start, end, parallel));

        if (align && start.Headings.Count == 0 && end.Headings.Count == 0)
            end = TrackAnchor.Free(TrackGuides.AlignEnd(network, start.Position, end.Position));
        var options = Options(start, end).Where(o => o.Count > 0).ToList();
        if (options.Count == 0)
            return Impossible(start, end, "Takový oblouk nejde položit");

        // The shortest that is gentle enough, or else the gentlest.
        var curves = options.Where(IsGentle).MinBy(o => o.Sum(c => c.Length))
            ?? options.MaxBy(o => o.Min(c => c.Radius))!;
        return new TrackPlan(curves, FindProblem(network, start, end, curves));
    }

    private static TrackPlan Impossible(TrackAnchor start, TrackAnchor end, string problem) =>
        new(start.Position.DistanceTo(end.Position) < 0.1f
            ? [] : [TrackCurve.Straight(start.Position, end.Position)], problem);

    private static bool IsGentle(IReadOnlyList<TrackCurve> curves) =>
        curves.All(c => c.Radius >= MinRadius - RadiusTolerance);

    private static IEnumerable<IReadOnlyList<TrackCurve>> Options(TrackAnchor start, TrackAnchor end)
    {
        bool startsFreely = start.Headings.Count == 0;
        bool endsFreely = end.Headings.Count == 0;
        if (startsFreely && endsFreely)
        {
            yield return [TrackCurve.Straight(start.Position, end.Position)];
        }
        else if (endsFreely)
        {
            foreach (float heading in start.Headings)
                if (TangentOrStraight(start.Position, heading, end.Position) is { } curve)
                    yield return [curve];
        }
        else if (startsFreely)
        {
            foreach (float heading in end.Headings)
                if (TrackCurve.Tangent(end.Position, heading, start.Position) is { } curve)
                    yield return [curve.Reversed()];
        }
        else
        {
            foreach (float leaving in start.Headings)
            {
                foreach (float back in end.Headings)
                {
                    float arriving = back + Mathf.Pi;
                    yield return ArcAndStraight(start.Position, leaving, end.Position, arriving);
                    yield return TwoArcs(start.Position, leaving, end.Position, arriving);
                }
            }
        }
    }

    /// <summary>Aiming almost straight ahead gives an exactly straight track.</summary>
    private static TrackCurve? TangentOrStraight(Vector2 start, float heading, Vector2 end)
    {
        var offset = end - start;
        float ahead = offset.Dot(TrackCurve.Direction(heading));
        float side = offset.Dot(TrackCurve.RightOf(heading));
        if (ahead > 0f && Mathf.Abs(Mathf.Atan2(side, ahead)) < StraightSnap)
            return new TrackCurve(start, heading, ahead, 0f);
        return TrackCurve.Tangent(start, heading, end);
    }

    /// <summary>One arc rounding the corner where the two directions meet, plus a straight for the rest.</summary>
    private static IReadOnlyList<TrackCurve> ArcAndStraight(Vector2 start, float leaving, Vector2 end, float arriving)
    {
        var from = TrackCurve.Direction(leaving);
        var to = TrackCurve.Direction(arriving);
        float cross = from.Cross(to);
        if (Mathf.Abs(cross) < 1e-4f)
            return [];
        float beforeCorner = (end - start).Cross(to) / cross;
        float afterCorner = (end - (start + from * beforeCorner)).Dot(to);
        if (beforeCorner <= 0f || afterCorner <= 0f)
            return [];

        var curves = new List<TrackCurve>();
        float straight = beforeCorner - afterCorner;
        var arcStart = start;
        if (straight > 0.05f)
        {
            arcStart = start + from * straight;
            curves.Add(new TrackCurve(start, leaving, straight, 0f));
        }
        var arcEnd = straight < -0.05f ? end + to * straight : end;
        if (TrackCurve.Tangent(arcStart, leaving, arcEnd) is not { } arc)
            return [];
        curves.Add(arc);
        if (straight < -0.05f)
            curves.Add(new TrackCurve(arcEnd, arriving, -straight, 0f));
        return curves;
    }

    /// <summary>Two arcs meeting smoothly, for S-bends and parallel shifts.</summary>
    internal static IReadOnlyList<TrackCurve> TwoArcs(Vector2 start, float leaving, Vector2 end, float arriving)
    {
        var from = TrackCurve.Direction(leaving);
        var to = TrackCurve.Direction(arriving);
        var offset = end - start;
        float along = offset.Dot(from + to);
        float turn = 2f * (1f - from.Dot(to));
        float reach;
        if (turn < 1e-5f)
        {
            if (along <= 0f)
                return [];
            reach = offset.LengthSquared() / (2f * along);
        }
        else
        {
            reach = (-along + Mathf.Sqrt(along * along + turn * offset.LengthSquared())) / turn;
        }

        var middle = (start + end + (from - to) * reach) / 2f;
        if (TrackCurve.Tangent(start, leaving, middle) is not { } first ||
            TrackCurve.Tangent(middle, first.EndHeading, end) is not { } second)
            return [];
        // Both straight: a single piece is cleaner.
        if (first.IsStraight && second.IsStraight)
            return [new TrackCurve(start, leaving, first.Length + second.Length, 0f)];
        return [first, second];
    }

    internal static string? FindProblem(
        TrackNetwork network, TrackAnchor start, TrackAnchor end, IReadOnlyList<TrackCurve> curves)
    {
        if (!IsGentle(curves))
            return $"Příliš ostrý oblouk: {curves.Min(c => c.Radius):0} m, nejméně {MinRadius:0} m";

        float total = curves.Sum(c => c.Length);
        var points = Sample(curves).ToList();
        const float limit = TileGrid.HalfWorldSize;
        if (points.Any(p => Mathf.Abs(p.Point.X) > limit || Mathf.Abs(p.Point.Y) > limit))
            return "Mimo mapu";
        if (network.Obstacles.Any(o => points.Any(p => o.HasPoint(p.Point))))
            return "Vede do kopce u tunelu";
        if (network.Platforms.Values.Any(o => points.Any(p => o.Locate(p.Point, PlatformClearance) != null)))
            return "Vede přes nástupiště";
        if (network.Buildings.Values.Any(b => points.Any(p => b.Contains(p.Point, BuildingClearance))))
            return "Vede přes budovu";

        foreach (var segment in network.Segments.Values)
        {
            float previousSide = 0f;
            foreach (var (point, distance) in points)
            {
                if (!segment.Curve.MayBeWithin(point, Clearance))
                {
                    previousSide = 0f;
                    continue;
                }
                float along = segment.Curve.ClosestDistance(point);
                var nearest = segment.Curve.PointAt(along);
                float gap = nearest.DistanceTo(point);

                bool parting = start.IsAttached && distance < PartingLength;
                bool joining = end.IsAttached && total - distance < PartingLength;
                if (gap < Clearance && !parting && !joining)
                    return "Příliš blízko jiné koleje";

                bool beside = along > 0f && along < segment.Curve.Length;
                float side = beside ? (point - nearest).Dot(TrackCurve.RightOf(segment.Curve.HeadingAt(along))) : 0f;
                if (Mathf.Abs(side) > 0.02f)
                {
                    if (previousSide * side < 0f && Mathf.Abs(previousSide) < 1.5f && gap < 1.5f)
                        return "Kříží jinou kolej";
                    previousSide = side;
                }
            }
        }

        if (!end.IsAttached && network.Find(points[^1].Point, Clearance) != null)
            return "Musí končit dál od jiných kolejí";
        if (!start.IsAttached && network.Find(points[0].Point, Clearance) != null)
            return "Musí začínat dál od jiných kolejí";
        // Catches laying along an existing track between two of its points.
        if (network.Find(points[points.Count / 2].Point, MinMiddleGap) != null)
            return "Vede po jiné koleji";
        return null;
    }

    private static IEnumerable<(Vector2 Point, float Distance)> Sample(IReadOnlyList<TrackCurve> curves)
    {
        float before = 0f;
        foreach (var curve in curves)
        {
            int steps = Mathf.Max(1, Mathf.CeilToInt(curve.Length));
            for (int i = 0; i < steps; i++)
            {
                float along = curve.Length * i / steps;
                yield return (curve.PointAt(along), before + along);
            }
            before += curve.Length;
        }
        yield return (curves[^1].End, before);
    }
}
