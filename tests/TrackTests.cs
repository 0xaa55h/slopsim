using System;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>Geometry, network and planner, without a scene.</summary>
public static class TrackTests
{
    private const float Close = 0.02f;

    public static void Run(Action<bool, string> check)
    {
        Curves(check);
        Laying(check);
        Switches(check);
        Joining(check);
        Refusals(check);
        Editing(check);
    }

    private static void Curves(Action<bool, string> check)
    {
        var arc = TrackCurve.Tangent(new Vector2(10, 5), 0.3f, new Vector2(200, 150))!.Value;
        check(arc.End.DistanceTo(new Vector2(200, 150)) < Close, "arc reaches its end");
        check(arc.Curvature > 0f, "bending towards +Z from +X is right");
        var back = arc.Reversed();
        check(back.End.DistanceTo(arc.Start) < Close && back.PointAt(30).DistanceTo(arc.PointAt(arc.Length - 30)) < Close,
            "reversed arc follows the same line");
        var (first, second) = arc.Split(80);
        check(first.End.DistanceTo(second.Start) < Close && second.End.DistanceTo(arc.End) < Close, "split arcs line up");
        var beside = arc.PointAt(70) + TrackCurve.RightOf(arc.HeadingAt(70)) * 6;
        check(Mathf.Abs(arc.ClosestDistance(beside) - 70) < Close, "closest point on a right-hand arc");
        beside = back.PointAt(70) + TrackCurve.RightOf(back.HeadingAt(70)) * -6;
        check(Mathf.Abs(back.ClosestDistance(beside) - 70) < Close, "closest point on a left-hand arc");
        check(TrackCurve.Tangent(Vector2.Zero, 0f, new Vector2(-50, 10)) == null, "no arc to a point behind");
    }

    private static void Laying(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        var plan = Lay(network, new Vector2(0, 0), new Vector2(100, 0));
        check(plan.IsValid && plan.Curves is [{ IsStraight: true }], "free track is straight");
        plan = Lay(network, new Vector2(100, 0), new Vector2(200, 20));
        check(plan.IsValid && plan.Curves is [{ IsStraight: false }], "continuing track curves");
        check(network.Nodes.Count == 3 && network.Segments.Count == 2, "continuing shares the joint");
        check(IsSmooth(network), "curve leaves smoothly");

        network = new TrackNetwork();
        Lay(network, new Vector2(0, 0), new Vector2(100, 0));
        plan = Lay(network, new Vector2(100, 0), new Vector2(200, 1));
        check(plan.IsValid && plan.Curves[0].IsStraight, "aiming almost straight gives a straight");
        plan = Lay(network, new Vector2(-150, 30), new Vector2(0, 0));
        check(plan.IsValid && IsSmooth(network) && network.Segments.Count == 3, "free start joins an open end smoothly");
    }

    private static void Switches(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        Lay(network, new Vector2(0, 0), new Vector2(200, 0));
        var plan = Lay(network, new Vector2(100, 0), new Vector2(180, 15));
        check(plan.IsValid && network.Segments.Count == 3 && network.Nodes.Count == 4, "starting mid-track makes a switch");

        int west = SegmentAt(network, new Vector2(50, 0));
        int east = SegmentAt(network, new Vector2(150, 0));
        int branch = SegmentAt(network, new Vector2(180, 15));
        check(Next(network, west, true).SequenceEqual(new[] { east, branch }.Order()), "switch leads both ways");
        check(Next(network, east, false).SequenceEqual([west]), "main leads back to the single side");
        check(Next(network, branch, false).SequenceEqual([west]), "branch leads back, never onto the main");
        check(Next(network, east, true).Length == 0, "open end leads nowhere");
        check(!Plan(network, new Vector2(100, 0), new Vector2(180, -15)).IsValid, "second switch at a joint is refused");

        // Both ends on the same segment.
        network = new TrackNetwork();
        Lay(network, new Vector2(-400, 0), new Vector2(400, 0));
        Lay(network, new Vector2(-300, 0), new Vector2(-220, 15));
        plan = Lay(network, new Vector2(-220, 15), new Vector2(100, 0));
        check(plan.IsValid && IsSmooth(network), $"loop closes onto the same track ({plan.Problem})");
        check(network.Nodes.Values.Count(n => Degree(network, n.Id) == 3) == 2, "loop has two switches");
    }

    private static void Joining(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        Lay(network, new Vector2(0, 0), new Vector2(50, 0));
        Lay(network, new Vector2(300, 250), new Vector2(300, 300));
        var plan = Lay(network, new Vector2(50, 0), new Vector2(300, 250));
        check(plan.IsValid && IsSmooth(network), $"corner joins two open ends ({plan.Problem})");

        network = new TrackNetwork();
        Lay(network, new Vector2(-200, 0), new Vector2(200, 0));
        Lay(network, new Vector2(-200, 5), new Vector2(200, 5));
        plan = Lay(network, new Vector2(-40, 0), new Vector2(40, 5));
        check(plan.IsValid && IsSmooth(network), $"crossover between tracks 5 m apart ({plan.Problem})");
        check(network.Nodes.Values.Count(n => Degree(network, n.Id) == 3) == 2, "crossover has two switches");
        plan = Lay(network, new Vector2(150, 0), new Vector2(70, 5));
        check(plan.IsValid && IsSmooth(network), $"opposite crossover ({plan.Problem})");
    }

    private static void Refusals(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        Lay(network, new Vector2(0, 0), new Vector2(200, 0));
        void Refused(Vector2 from, Vector2 to, string name)
        {
            var plan = Plan(network, from, to);
            check(!plan.IsValid, $"{name}: {plan.Problem}");
        }
        Refused(new Vector2(200, 0), new Vector2(250, 40), "tight curve");
        Refused(new Vector2(200, 0), new Vector2(205, 0), "tiny track");
        Refused(new Vector2(100, -50), new Vector2(100, 50), "crossing");
        Refused(new Vector2(0, 2), new Vector2(200, 2), "parallel track 2 m away");
        Refused(new Vector2(50, 0), new Vector2(150, 0), "laying along a track");
        Refused(new Vector2(50, 0), new Vector2(150, 1), "nearly laying along a track");
        Refused(new Vector2(1990, 0), new Vector2(2060, 0), "leaving the map");
        Lay(network, new Vector2(100, 40), new Vector2(200, 40));
        Refused(new Vector2(60, 0), new Vector2(190, 48), "branch crossing a third track");
        check(Plan(network, new Vector2(0, 5), new Vector2(90, 5)).IsValid, "parallel track 5 m away is fine");
    }

    private static void Editing(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        int changes = 0;
        network.Changed += () => changes++;
        Lay(network, new Vector2(0, 0), new Vector2(200, 0));
        Lay(network, new Vector2(100, 0), new Vector2(180, 15));
        network.Undo();
        check(network.Segments.Count == 1 && network.Nodes.Count == 2, "undo removes the branch and its switch");

        int id = network.Segments.Keys.Single();
        var fitted = new TrackEquipment(Catenary.Ac25kV, true, Sleepers.Wood, TrackBed.Slab);
        network.SetEquipment([id], fitted);
        Lay(network, new Vector2(100, 0), new Vector2(180, 15));
        check(network.Segments.Values.Count(s => s.Equipment == fitted) == 2, "split halves keep their equipment");
        network.Undo();
        network.Undo();
        check(network.Segments[id].Equipment == default, "undo restores equipment");

        network.Remove([id]);
        check(network.Segments.Count == 0 && network.Nodes.Count == 0, "removing track removes unused joints");
        network.Undo();
        check(network.Segments.Count == 1 && network.Nodes.Count == 2, "undo restores removed track");
        network.Undo();
        check(!network.Undo(), "nothing left to undo");
        check(changes == 10, $"every edit is announced ({changes})");
    }

    private static TrackPlan Plan(TrackNetwork network, Vector2 from, Vector2 to) =>
        TrackPlanner.Plan(network, network.AnchorAt(from, 0.5f), network.AnchorAt(to, 0.5f));

    private static TrackPlan Lay(TrackNetwork network, Vector2 from, Vector2 to)
    {
        var start = network.AnchorAt(from, 0.5f);
        var end = network.AnchorAt(to, 0.5f);
        var plan = TrackPlanner.Plan(network, start, end);
        if (plan.IsValid)
            network.Build(start, end, plan.Curves, default);
        return plan;
    }

    /// <summary>Every segment meets its joints in place and in line with them.</summary>
    private static bool IsSmooth(TrackNetwork network) => network.Segments.Values.All(s =>
        Fits(network.Nodes[s.StartNode], s.Curve.Start, s.Curve.Heading) &&
        Fits(network.Nodes[s.EndNode], s.Curve.End, s.Curve.EndHeading));

    private static bool Fits(TrackNode node, Vector2 point, float heading) =>
        node.Position.DistanceTo(point) < Close && Mathf.Abs(Mathf.Sin(heading - node.Heading)) < 0.002f;

    private static int SegmentAt(TrackNetwork network, Vector2 point) => network.Find(point, 0.5f)!.Value.SegmentId;

    private static int[] Next(TrackNetwork network, int segment, bool forward) =>
        network.Continuations(new TrackTravel(segment, forward)).Select(t => t.SegmentId).Order().ToArray();

    private static int Degree(TrackNetwork network, int node) =>
        network.Segments.Values.Sum(s => (s.StartNode == node ? 1 : 0) + (s.EndNode == node ? 1 : 0));
}
