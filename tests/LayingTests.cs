using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>Parallel guides, bundles of tracks and the map's tunnels, without a scene.</summary>
public static class LayingTests
{
    private const float Spacing = 5f;

    public static void Run(Action<bool, string> check)
    {
        Guides(check);
        Bundles(check);
        Directions(check);
        Tunnels(check);
        Overhead(check);
        BareSpots(check);
        LongTrack(check);
        HungSignals(check);
        Crossovers(check);
    }

    private static void Crossovers(Action<bool, string> check)
    {
        TrackNetwork Pair(float length, float spacing, float curvature = 0f, bool opposite = false)
        {
            var made = new TrackNetwork();
            var left = new TrackCurve(new Vector2(-length / 2f, 0), 0f, length, curvature);
            var right = left.Offset(spacing)!.Value;
            if (opposite)
                right = right.Reversed();
            foreach (var curve in new[] { left, right })
                made.Build(TrackAnchor.Free(curve.Start), TrackAnchor.Free(curve.End), [curve], new TrackEquipment(Catenary.Ac25kV));
            return made;
        }
        void Build(TrackNetwork made, Crossover crossover) => made.Build([crossover.Job!], crossover.Equipment);

        foreach (var (speed, radius) in CrossoverPlanner.Choices)
        {
            foreach (float spacing in new[] { 4f, 4.75f, 5f, 6f, 12f })
            {
                foreach (float curvature in new[] { 0f, 1 / 2000f, -1 / 2000f })
                {
                    var made = Pair(500, spacing, curvature, opposite: spacing == 6f);
                    var middle = made.Segments.Values.First().Curve;
                    var point = middle.PointAt(250) + TrackCurve.RightOf(middle.HeadingAt(250)) * spacing / 2f;
                    foreach (bool flipped in new[] { false, true })
                    {
                        var plan = CrossoverPlanner.Plan(made, point, radius, flipped);
                        if (!plan.IsValid || plan.Speed != speed)
                        {
                            check(false, $"crossover {speed} km/h, {spacing} m apart, curvature {curvature}: {plan.Problem} {plan.Speed}");
                            continue;
                        }
                        Build(made, plan);
                        bool joined = made.Segments.Count == 6 && made.Nodes.Values.Count(n => made.AnchorAt(n).Headings.Count == 0) == 2;
                        made.Undo();
                        if (!joined || made.Segments.Count != 2)
                            check(false, $"crossover {speed} km/h, {spacing} m apart is joined by two switches and undone at once");
                    }
                }
            }
        }
        check(true, "crossovers of every speed fit every spacing, straight and curved");

        var network = Pair(300, 5);
        var near = CrossoverPlanner.Plan(network, new Vector2(0, 1), 195, false).Job!;
        var far = CrossoverPlanner.Plan(network, new Vector2(0, 4), 195, false).Job!;
        check(near.Start.Position.DistanceTo(far.Start.Position) < 0.01f, "the diagonal does not depend on the nearer track");
        check(Mathf.Abs(near.Start.Position.X + near.End.Position.X) < 0.1f, "it is centred on the mouse");
        var flip = CrossoverPlanner.Plan(network, new Vector2(0, 1), 195, true).Job!;
        check(Mathf.Abs(flip.Start.Position.Y - near.End.Position.Y) < 0.01f, "flipping starts from the other track");

        Build(network, CrossoverPlanner.Plan(network, new Vector2(0, 2), 195, false));
        check(network.Segments.Values.All(s => s.Equipment.Catenary == Catenary.Ac25kV), "it is electrified like its tracks");
        var from = network.Find(new Vector2(-140, 0), 0.1f)!.Value;
        var to = network.Find(new Vector2(140, 5), 0.1f)!.Value;
        check(PathFinder.Between(network, from, true, to) != null, "a train can change tracks over it");
        check(!CrossoverPlanner.Plan(network, new Vector2(0, 2), 195, true).IsValid, "no second one across it");
        check(!CrossoverPlanner.Plan(network, new Vector2(8, 2), 195, false).IsValid, "nor one overlapping it");
        var next = CrossoverPlanner.Plan(network, new Vector2(70, 2), 195, true);
        check(next.IsValid, $"but one right after it ({next.Problem})");
        check(!CrossoverPlanner.Plan(network, new Vector2(140, 2), 195, false).IsValid, "not past the end of the tracks");
        check(CrossoverPlanner.Plan(network, new Vector2(-100, -30), 195, false).Job == null, "none away from track");
        check(CrossoverPlanner.Plan(Pair(300, 30), Vector2.Zero, 195, false).Job == null, "none between distant tracks");
    }

    private static void Overhead(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        var wired = new TrackEquipment(Catenary.Ac25kV);
        void Lay(float from, float to, float side, TrackEquipment equipment)
        {
            var (a, b) = (new Vector2(from, side), new Vector2(to, side));
            network.Build(network.AnchorAt(a, 0.1f), network.AnchorAt(b, 0.1f), [TrackCurve.Straight(a, b)], equipment);
        }
        OverheadLine LineAt(float x, float side)
        {
            return OverheadPlanner.Plan(network)[network.Find(new Vector2(x, side), 0.1f)!.Value.SegmentId];
        }

        Lay(0, 200, 0, wired);
        var line = LineAt(100, 0);
        check(line.WireFrom == line.Hangs[0].Along && line.WireTo == line.Hangs[^1].Along, "a lone wire runs from pole to pole");
        check(line.WireFrom < 1f && line.WireTo > 199f, "with poles right at the track's ends");
        check(line.Supports.Select(x => x.Tension).ToList() is [-1, .., 1] and var taut && taut.Count(t => t != 0) == 2,
            "and only those two keep it taut");

        Lay(200, 400, 0, wired);
        var (first, second) = (LineAt(100, 0), LineAt(300, 0));
        check(first.WireTo == 200f && second.WireFrom == 0f, "the wire goes on over a joint");
        var gaps = first.Hangs.Select(s => s.Along).Concat(second.Hangs.Select(s => s.Along + 200f)).ToList();
        check(gaps.Zip(gaps.Skip(1), (a, b) => b - a).All(g => g is > 40f and < 70f), "with even poles across it");
        Lay(400, 600, 0, default);
        check(LineAt(300, 0).WireTo < 200f, "it ends at a pole where track without catenary begins");
        Lay(700, 712, 0, wired);
        check(LineAt(705, 0) is { Supports.Count: 2 } shortLine && shortLine.WireFrom < 1f, "short track has a pole at both ends");

        for (int i = 1; i <= 4; i++)
            Lay(0, 200, 100 + i * 5, wired);
        check(Enumerable.Range(1, 4).All(i => LineAt(100, 100 + i * 5) is { Hangs.Count: > 1 } l && l.WireFrom == l.Hangs[0].Along && l.Hangs.All(h => h.IsFromBeam)),
            "every track of a tight group has supports");
        List<WireSupport> Between(float from, float to) => OverheadPlanner.Plan(network).Values
            .Where(l => l.Segment.Curve.Start.Y >= from && l.Segment.Curve.Start.Y <= to).SelectMany(l => l.Supports).ToList();
        var shared = Between(105, 120);
        check(shared.Count == 4 && shared.All(x => x.HasBeam && x.Feet.Count == 2 && x.BeamTo - x.BeamFrom is > 20f and < 22f),
            $"four tracks share one row of gantries ({shared.Count})");
        check(shared.Count(x => x.Tension != 0) == 2, "whose first and last keep the wires taut");

        Lay(0, 200, 300, wired);
        Lay(0, 200, 305, wired);
        check(Between(300, 305) is { Count: 8 } pair && pair.All(x => !x.HasBeam), "two tracks have a mast beside each");
        Lay(0, 200, 310, wired);
        check(Between(300, 310) is { Count: 4 } three && three.All(x => x.HasBeam), "a third one makes them share gantries");
        for (int i = 0; i < 12; i++)
            Lay(0, 200, 500 + i * 6, wired);
        check(Between(500, 566) is { Count: 4 } wide && wide.All(x => x.Feet.Count == 4), "a wide gantry has masts between the tracks");
        // Four tracks in pieces that start in different places, like between the switches of a station.
        for (int i = 0; i < 4; i++)
            for (int x = 0; x < 200; x += 10)
                Lay(x == 0 ? 0 : x + i * 2, x == 190 ? 200 : x + 10 + i * 2, 800 + i * 5, wired);
        var rows = Between(800, 815).Count;
        check(rows is 4 or 5, $"track in short pieces needs no more gantries than in one piece ({rows})");
        Lay(0, 200, 700, default);
        Lay(0, 200, 705, wired);
        Lay(0, 200, 710, default);
        check(Between(705, 705).All(x => x.HasBeam && x.BeamFrom < -7f && x.BeamTo > 7f), "a track with no room beside it gets a gantry of its own");
    }

    private static void BareSpots(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        var wired = new TrackEquipment(Catenary.Dc3kV);
        void Lay(float side)
        {
            var (a, b) = (new Vector2(0, side), new Vector2(400, side));
            network.Build(network.AnchorAt(a, 0.1f), network.AnchorAt(b, 0.1f), [TrackCurve.Straight(a, b)], wired);
        }
        List<(WireSupport Support, TrackCurve Owner)> Masts() =>
            OverheadPlanner.Plan(network).Values.SelectMany(l => l.Supports.Select(s => (s, l.Segment.Curve))).ToList();
        int Hangs() => OverheadPlanner.Plan(network).Values.Sum(l => l.Hangs.Count);
        Vector2 Foot((WireSupport Support, TrackCurve Owner) mast) => mast.Owner.PointAt(mast.Support.Along)
            + TrackCurve.RightOf(mast.Owner.HeadingAt(mast.Support.Along)) * mast.Support.Feet[0];

        Lay(0);
        var (all, hangs) = (Masts(), Hangs());
        var gone = all[all.Count / 2];
        network.RemoveMast(Foot(gone));
        check(Masts().Count == all.Count - 1 && Masts().All(m => Foot(m).DistanceTo(Foot(gone)) > 20f), "the player can take away a mast");
        check(Hangs() == hangs - 1 && OverheadPlanner.Plan(network).Values.Single() is { WireFrom: < 1f, WireTo: > 399f }, "and the wire goes on without it");
        check(OverheadPlanner.MountAt(network, network.AnchorAt(gone.Owner.PointAt(gone.Support.Along), 1f), 0f) == SignalMount.Ground,
            "nothing can be hung there");
        network.PlaceSignal(network.AnchorAt(new Vector2(30, 0), 1f), 0f, SignalType.Block);
        check(Masts().All(m => Foot(m).DistanceTo(Foot(gone)) > 8f), "it stays away when the track is divided");
        network.Undo();
        check(network.Undo() && Masts().Count == all.Count && network.BareSpots.Count == 0, "undo puts it back");
        network.RemoveMast(Foot(gone));
        network.SetEquipment(network.Segments.Keys.ToList(), wired);
        check(Masts().Count == all.Count, "so does fitting the track with the same catenary again");
        network.RemoveMast(Foot(gone));
        network.Remove(network.Segments.Keys.ToList());
        check(network.BareSpots.Count == 0, "nothing is remembered once the track is gone");

        for (int i = 0; i < 4; i++)
            Lay(100 + i * 5);
        (all, hangs) = (Masts(), Hangs());
        network.RemoveMast(Foot(all[all.Count / 2]));
        check(all.All(m => m.Support.HasBeam) && Masts().Count == all.Count - 1 && Hangs() == hangs - 4, "a gantry goes with all it carried");
        foreach (var mast in Masts())
            network.RemoveMast(Foot(mast));
        check(Masts().Count == 0 && Hangs() == 0, "all of them can go");
    }

    /// <summary>Textures jitter in front of a moving camera on triangles hundreds of metres long.</summary>
    private static void LongTrack(Action<bool, string> check)
    {
        var mesh = TrackMesher.Sweep(TrackCurve.Straight(Vector2.Zero, new Vector2(900, 0)), new StandardMaterial3D(), TrackMesher.Box(0f, 3f, 0f, 0.5f));
        var corners = mesh.GetFaces();
        float longest = Enumerable.Range(0, corners.Length / 3).Max(i => Mathf.Abs(corners[3 * i].DistanceTo(corners[3 * i + 1])));
        check(longest <= 21f, $"long straight track is made of short pieces ({longest:0} m)");
    }

    private static void HungSignals(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        var wired = new TrackEquipment(Catenary.Dc3kV);
        void Lay(float side, TrackEquipment equipment) => network.Build(TrackAnchor.Free(new Vector2(0, side)), TrackAnchor.Free(new Vector2(400, side)),
            [TrackCurve.Straight(new Vector2(0, side), new Vector2(400, side))], equipment);
        TrackSignal Hang(float x, float side, float heading) =>
            network.PlaceSignal(network.AnchorAt(new Vector2(x, side), 1f), heading, SignalType.Block, 0, true);
        List<WireHang> At(TrackSignal signal) => OverheadPlanner.Plan(network).Values.SelectMany(l => l.Hangs
            .Where(h => l.Segment.Curve.PointAt(h.Along).DistanceTo(network.Nodes[signal.NodeId].Position) < 0.1f)).ToList();
        SignalMount Mount(float x, float side, float heading) =>
            OverheadPlanner.MountAt(network, network.AnchorAt(new Vector2(x, side), 1f), heading);

        Lay(0, wired);
        check(Mount(90, 0, 0f) == SignalMount.Pole, "a signal over a single track goes to a mast");
        var signal = Hang(90, 0, 0f);
        check(At(signal) is [{ Holder: > 0f, IsFromBeam: false }], "which moves to the signal, on its right");
        check(Mount(90, 0, Mathf.Pi) == SignalMount.Beam, "one more for the other direction needs a beam");
        Hang(90, 0, Mathf.Pi);
        check(At(signal) is [{ IsFromBeam: true }], "and gets it");
        check(network.Undo() && At(signal) is [{ IsFromBeam: false }], "undo takes it back");

        for (int i = 0; i < 3; i++)
            Lay(100 + i * 5, wired);
        int before = OverheadPlanner.Plan(network).Values.Sum(l => l.Supports.Count(x => x.HasBeam));
        var gantry = OverheadPlanner.Plan(network).Values.First(l => l.Segment.Curve.Start.Y == 100f).Hangs[2].Along;
        var inner = Hang(gantry, 105, 0f);
        var other = Hang(gantry, 110, Mathf.Pi);
        check(At(inner).All(h => h.IsFromBeam) && At(other).All(h => h.IsFromBeam) && At(inner).Count > 0 && At(other).Count > 0,
            "signals over a group hang from its gantry");
        int after = OverheadPlanner.Plan(network).Values.Sum(l => l.Supports.Count(x => x.HasBeam));
        check(before == after, $"and share it ({before} gantries, then {after})");

        Lay(200, default);
        check(Mount(100, 200, 0f) == SignalMount.Ground, "without catenary it stands on the ground");
    }

    /// <summary>A straight, an arc and a straight, laid in three pieces.</summary>
    private static TrackNetwork Bend()
    {
        var network = new TrackNetwork();
        Lay(network, new Vector2(-300, 0), new Vector2(0, 0));
        Lay(network, new Vector2(0, 0), new Vector2(300, 120));
        var end = network.Find(new Vector2(300, 120), 1f)!.Value;
        var curve = network.Segments[end.SegmentId].Curve;
        Lay(network, curve.End, curve.End + TrackCurve.Direction(curve.EndHeading) * 200);
        return network;
    }

    private static void Guides(Action<bool, string> check)
    {
        var network = Bend();
        var anchor = Snap(network, new Vector2(-100, 6));
        check(anchor.Guide != null && anchor.Position.DistanceTo(new Vector2(-100, 5)) < 0.01f, "snaps beside a track");
        check(Snap(network, new Vector2(-100, 1)).SegmentId != null, "the track itself wins when nearer");
        check(Snap(network, new Vector2(-299, 1)).NodeId != null, "track ends are favoured");
        check(Snap(network, new Vector2(-100, 40)) is { Guide: null, IsAttached: false }, "far away nothing snaps");

        foreach (float side in new[] { 1f, -1f })
        {
            network = Bend();
            var far = network.Nodes.Values.MaxBy(n => n.Position.X)!;
            var farSide = far.Position + TrackCurve.RightOf(far.Heading) * side * Spacing;
            var start = Snap(network, new Vector2(-300, side * Spacing));
            var plan = TrackPlanner.Plan(network, start, Snap(network, farSide));
            check(plan.IsValid && plan.Curves.Count == 3, $"follows a bend on side {side} ({plan.Problem})");
            check(plan.Curves.All(c => new[] { 0f, 0.3f, 0.7f, 1f }.All(t => Mathf.Abs(Gap(network, c.PointAt(c.Length * t)) - Spacing) < 0.02f)),
                "keeps its distance all along");

            // In two goes, the second from the end of the first, and once backwards.
            var middle = Snap(network, new Vector2(-50, side * Spacing));
            Build(network, start, middle);
            var rest = TrackPlanner.Plan(network, network.AnchorAt(middle.Position, 0.1f), Snap(network, farSide));
            check(rest.IsValid && rest.Curves.Count == 3 && Mathf.Abs(rest.Curves[1].Radius - plan.Curves[1].Radius) < 0.1f,
                $"a second piece goes on following ({rest.Problem})");
            var back = TrackPlanner.Plan(network, Snap(network, farSide), network.AnchorAt(middle.Position, 0.1f));
            check(back.IsValid && Mathf.Abs(back.Length - rest.Length) < 0.1f, "also from the far end back to it");
        }

        network = Bend();
        var bent = TrackPlanner.Plan(network, TrackAnchor.Free(new Vector2(-300, 60)), Snap(network, new Vector2(-100, 5)));
        check(bent.IsValid && Mathf.Abs(Mathf.Sin(bent.Curves[^1].EndHeading)) < 0.001f, $"a track from elsewhere ends parallel ({bent.Problem})");
        var onwards = TrackPlanner.Plan(network, Snap(network, new Vector2(-100, 5)), TrackAnchor.Free(new Vector2(-220, 40)));
        check(onwards.IsValid && Mathf.Abs(Mathf.Sin(onwards.Curves[0].Heading)) < 0.001f, $"a track from beside starts parallel ({onwards.Problem})");
    }

    private static void Bundles(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        var bundle = TrackPlanner.PlanBundle(network, TrackAnchor.Free(Vector2.Zero), TrackAnchor.Free(new Vector2(200, 0)), 4, Spacing);
        check(bundle.IsValid && bundle.Jobs.Count == 4, "four tracks at once");
        var end = network.Build(bundle.Jobs, default);
        check(network.Segments.Count == 4 && network.Find(new Vector2(100, 15), 0.1f) != null, "they lie side by side");

        bundle = TrackPlanner.PlanBundle(network, network.AnchorAt(end), TrackAnchor.Free(new Vector2(450, 80)), 4, Spacing);
        check(bundle.IsValid, $"the bundle continues in a curve ({bundle.Problem})");
        network.Build(bundle.Jobs, default);
        check(network.Segments.Count == 8 && network.Nodes.Count == 12, "every track is joined to its own");
        network.Undo();
        network.Undo();
        check(network.Segments.Count == 0, "a bundle is one step to undo");

        bundle = TrackPlanner.PlanBundle(network, TrackAnchor.Free(Vector2.Zero), TrackAnchor.Free(new Vector2(200, 0)), 2, -Spacing);
        network.Build(bundle.Jobs, default);
        check(network.Find(new Vector2(100, -5), 0.1f) != null, "a negative spacing lays them on the left");

        // 192 m passes alone, but not with a track inside it.
        network = new TrackNetwork();
        var start = network.Build(TrackAnchor.Free(Vector2.Zero), TrackAnchor.Free(new Vector2(100, 0)),
            [TrackCurve.Straight(Vector2.Zero, new Vector2(100, 0))], default);
        var target = TrackAnchor.Free(new TrackCurve(new Vector2(100, 0), 0, 150, 1 / 192f).End);
        check(TrackPlanner.PlanBundle(network, network.AnchorAt(start), target, 1, Spacing).IsValid, "a single track just fits");
        check(!TrackPlanner.PlanBundle(network, network.AnchorAt(start), target, 2, Spacing).IsValid, "the inner track counts too");
    }

    private static void Directions(Action<bool, string> check)
    {
        var network = Bend();
        var plan = TrackPlanner.Plan(network, TrackAnchor.Free(new Vector2(-280, 60)), TrackAnchor.Free(new Vector2(-80, 65)));
        check(Mathf.Abs(Mathf.Sin(plan.Curves[0].Heading)) < 0.0001f, "a nearly parallel straight becomes parallel");
        plan = TrackPlanner.Plan(network, TrackAnchor.Free(new Vector2(-280, 60)), TrackAnchor.Free(new Vector2(-283, 200)));
        check(Mathf.Abs(Mathf.Cos(plan.Curves[0].Heading)) < 0.0001f, "or square");
        plan = TrackPlanner.Plan(network, TrackAnchor.Free(new Vector2(-280, 60)), TrackAnchor.Free(new Vector2(-80, 65)), align: false);
        check(Mathf.Abs(Mathf.Sin(plan.Curves[0].Heading)) > 0.01f, "unless snapping is off");
    }

    private static void Tunnels(Action<bool, string> check)
    {
        bool westEast = false, northSouth = false;
        for (int seed = 0; seed < 50; seed++)
        {
            var pair = MapTunnels.Generate(seed);
            float limit = TileGrid.HalfWorldSize;
            bool opposite = pair.Count == 2 && Mathf.Cos(pair[0].Heading - pair[1].Heading) < -0.999f;
            bool onMap = pair.All(t => t.Tracks().Count() == 2 &&
                t.Tracks().All(c => Mathf.Max(c.Start.Abs().X, c.Start.Abs().Y) < limit && Mathf.Max(c.End.Abs().X, c.End.Abs().Y) < limit));
            if (!opposite || !onMap)
                check(false, $"seed {seed} gives two tunnels on opposite edges");
            westEast |= Mathf.Abs(pair[0].Portal.X) > 2000;
            northSouth |= Mathf.Abs(pair[0].Portal.Y) > 2000;
        }
        check(westEast && northSouth, "tunnels lie on either pair of edges");
        check(MapTunnels.Generate(7).SequenceEqual(MapTunnels.Generate(7)), "same seed, same tunnels");

        var network = new TrackNetwork();
        var tunnel = MapTunnels.Generate(1)[0];
        network.AddObstacle(tunnel.Hill());
        foreach (var track in tunnel.Tracks())
            network.AddFixed(track, default);
        check(!network.Undo() && network.Segments.Count == 2, "tunnel tracks cannot be undone");

        var ahead = TrackCurve.Direction(tunnel.Heading);
        var mouth = tunnel.Tracks().First().End;
        var bundle = TrackPlanner.PlanBundle(network, network.AnchorAt(mouth, 0.1f), TrackAnchor.Free(mouth + ahead * 300), 2, Spacing);
        check(bundle.IsValid, $"both tunnel tracks can be continued together ({bundle.Problem})");
        network.Build(bundle.Jobs, default);
        check(network.Nodes.Count == 6, "and are joined to them");
        int inside = network.Find(tunnel.Portal + TrackCurve.RightOf(tunnel.Heading) * -2.5f, 0.5f)!.Value.SegmentId;
        check(network.StretchAt(inside).Count == 1, "tunnel track is a piece of its own");
        network.Remove(network.Segments.Keys.ToList());
        check(network.Segments.Count == 2 && network.Segments.Values.All(s => s.Fixed), "removing everything leaves the tunnels");

        var across = TrackCurve.RightOf(tunnel.Heading) * 60;
        var hill = tunnel.Portal - ahead * 25;
        check(!TrackPlanner.Plan(network, TrackAnchor.Free(hill - across), TrackAnchor.Free(hill + across)).IsValid, "no track through the hill");
    }

    private static TrackAnchor Snap(TrackNetwork network, Vector2 point) => TrackGuides.Snap(network, point, 3f, Spacing);

    private static float Gap(TrackNetwork network, Vector2 point)
    {
        var near = network.Find(point, 50f)!.Value;
        return network.Segments[near.SegmentId].Curve.PointAt(near.Distance).DistanceTo(point);
    }

    private static void Lay(TrackNetwork network, Vector2 from, Vector2 to) =>
        Build(network, network.AnchorAt(from, 0.5f), network.AnchorAt(to, 0.5f));

    private static void Build(TrackNetwork network, TrackAnchor start, TrackAnchor end)
    {
        var plan = TrackPlanner.Plan(network, start, end);
        if (!plan.IsValid)
            throw new InvalidOperationException($"Test track: {plan.Problem}");
        network.Build(start, end, plan.Curves, default);
    }
}
