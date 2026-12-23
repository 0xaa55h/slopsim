using System;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>Platforms, crosswalks and buffer stops, without a scene.</summary>
public static class StationTests
{
    private static readonly PlatformWish Modern = new(StationStyle.Modern, false, null);
    private static readonly PlatformWish Old = new(StationStyle.Old, false, null);

    public static void Run(Action<bool, string> check)
    {
        Shapes(check);
        Obstacles(check);
        Dips(check);
        Crosswalks(check);
        DeadEnds(check);
        Masts(check);
        Roofs(check);
    }

    private static void Roofs(Action<bool, string> check)
    {
        var network = Lines(0);
        network.Add(Plan(network, new(-150, 0), new(50, 3), 1, Modern with { HasRoof = true }).Platform!);
        float? RoomAt(float x, float heading) => SignalView.RoomBeside(network, new Vector2(x, 0), heading);
        check(RoomAt(-50, 0f) is > 2f and < 4f && RoomAt(-50, Mathf.Pi) == null && RoomAt(150, 0f) == null, $"a signal knows how much room is below a roof ({RoomAt(-50, 0f):0.00} m)");
        var paint = new SignalPaint();
        bool Fits(SignalType type)
        {
            var model = new SignalModel(type, 60, paint, SignalMount.Ground, RoomAt(-50, 0f));
            bool fits = model.Top * model.Size <= RoomAt(-50, 0f);
            model.Free();
            return fits;
        }
        check(Enum.GetValues<SignalType>().All(Fits), "every signal fits below it");
        var open = new SignalModel(SignalType.Entry, 60, paint);
        check(open.Size < 1f && open.Top * open.Size is > 5f and < 6.5f, "and stands tall in the open");
        open.Free();
    }

    private static TrackNetwork Lines(params float[] offsets)
    {
        var network = new TrackNetwork();
        foreach (float z in offsets)
            Lay(network, new(-200, z), new(200, z));
        return network;
    }

    private static bool Lay(TrackNetwork network, Vector2 from, Vector2 to, Catenary catenary = Catenary.None)
    {
        var (start, end) = (network.AnchorAt(from, 1f), network.AnchorAt(to, 1f));
        var plan = TrackPlanner.Plan(network, start, end);
        if (plan.IsValid)
            network.Build(start, end, plan.Curves, new TrackEquipment(catenary));
        return plan.IsValid;
    }

    private static PlatformPlan Plan(TrackNetwork network, Vector2 from, Vector2 to, float side, PlatformWish wish) =>
        PlatformPlanner.Plan(network, from, new Vector2(0, side), to, wish);

    private static void Shapes(Action<bool, string> check)
    {
        var single = Lines(0);
        var plan = Plan(single, new(-50, 0), new(50, 7), 1, Modern);
        check(plan is { IsValid: true, Platform: { IsIsland: false, Width: 4f } p } && Mathf.Abs(p.Length - 100) < 0.1f, "a platform beside one track");
        check(plan.Platform!.Locate(new(0, 3)) is { } place && Mathf.Abs(place.Along - 50) < 0.1f && Mathf.Abs(place.Across - 1.33f) < 0.01f,
            "places on it are measured from its start and edge");
        check(plan.Platform.Locate(new(0, -3)) == null && plan.Platform.Locate(new(60, 3)) == null, "it is only on its side and as long as it is");
        var back = Plan(single, new(50, 0), new(-50, 7), 1, Modern).Platform!;
        check(back.Side == -1 && back.Locate(new(0, 3)) != null, "drawn the other way it lies on the same side");
        check(!Plan(single, new(0, 0), new(5, 3), 1, Modern).IsValid, "a very short one is refused");
        check(Plan(single, new(0, 0), new(50, 3), 1, Modern with { Width = 6f }).Platform!.Width == 6f, "its width can be chosen");

        var pair = Lines(0, 10);
        var island = Plan(pair, new(-50, 0), new(50, 9), 1, Modern).Platform!;
        check(island.IsIsland && Mathf.Abs(island.Width - (10 - 2 * 1.67f)) < 0.02f, $"it fills the room between two tracks ({island.Width:0.00} m)");
        check(!Plan(Lines(0, 5), new(-50, 0), new(50, 3), 1, Modern).IsValid, "a modern one needs more than 5 m between the tracks");
        check(Plan(Lines(0, 5), new(-50, 0), new(50, 3), 1, Old) is { IsValid: true, Platform.IsIsland: true }, "an old one fits there");
        check(Plan(pair, new(-50, 0), new(50, 3), 1, Modern with { Width = 3f }).Platform is { IsIsland: false, Width: 3f }, "a narrow one leaves the rest free");

        var bent = new TrackNetwork();
        Lay(bent, new(0, 0), new(100, 0));
        Lay(bent, new(100, 0), new(200, 20));
        bent.PlaceSignal(bent.AnchorAt(new Vector2(50, 0), 1f), 0f, SignalType.Exit);
        var curved = Plan(bent, new(20, 0), new(190, 21), -1, Modern);
        check(curved is { IsValid: true, Platform.Path.Count: 3 } && curved.Platform!.Edge > 1.67f, "it follows a track over joints and round a curve, further away");

        bent.Add(curved.Platform!);
        check(bent.Platforms.Count == 1 && bent.Undo() && bent.Platforms.Count == 0, "undo takes it away");
        var first = pair.Add(island);
        check(Plan(pair, new(-50, 10), new(50, 13), 1, Modern).Platform!.Number == 2, "platforms are numbered");
        pair.Remove(pair.Segments.Keys.ToList());
        check(pair.Platforms.Values.Single() == first, "it stays when the track is removed");
    }

    private static void Obstacles(Action<bool, string> check)
    {
        var network = Lines(0);
        network.Add(Plan(network, new(-50, 0), new(50, 3), 1, Modern).Platform!);
        check(!Lay(network, new(-100, 0), new(0, 12)) && !Lay(network, new(0, -40), new(0, 40)), "no track leads through a platform");
        check(Lay(network, new(-100, 20), new(100, 20)), "but it may pass by");
        check(!Plan(network, new(0, 0), new(80, 3), 1, Modern).IsValid, "platforms do not overlap");
        check(Plan(network, new(0, 0), new(80, -3), -1, Modern).IsValid, "one on the other side is fine");
        var branching = Lines(0);
        Lay(branching, new(0, 0), new(80, 10));
        check(!Plan(branching, new(-50, 0), new(60, -1), 1, Modern).IsValid, "nor does one stand on a branching track");
        check(Plan(branching, new(-50, 0), new(60, 8), 1, Modern).IsValid, "but it can follow the branch");
        check(Plan(branching, new(-50, 0), new(-5, 3), 1, Modern).IsValid, "it may end before the switch");
    }

    private static void Dips(Action<bool, string> check)
    {
        var network = Lines(0, 10);
        var platform = network.Add(Plan(network, new(-50, 0), new(50, 9), 1, Modern).Platform!);
        check(Mathf.Abs(Ground.HeightAt(network, new(0, 5)) - 1.07f) < 0.001f && Ground.HeightAt(network, new(0, -5)) == 0f, "one stands on a platform or on the ground");
        network.Add(CrosswalkPlanner.Plan(network, new(0, -4), 0f, new(0, 5), StationStyle.Modern).Crosswalk);
        check(Ground.HeightAt(network, new(0, 3)) == Crosswalk.Top && Ground.HeightAt(network, new(30, 3)) == platform.Top, "a crosswalk lowers it to the rails");
        float half = Ground.HeightAt(network, new(1.3f + platform.RampLength / 2f, 3));
        check(half > Crosswalk.Top + 0.2f && half < platform.Top - 0.2f, "with ramps beside it");
        network.Undo();
        check(Ground.HeightAt(network, new(0, 3)) == platform.Top, "without the crosswalk it is level again");
    }

    private static void Crosswalks(Action<bool, string> check)
    {
        var network = Lines(0, 5, 15);
        CrosswalkPlan Over(float from, float to, float x = 0) => CrosswalkPlanner.Plan(network, new(x, from), 0f, new(x + 7, to), StationStyle.Old);
        var plan = Over(-4, 19);
        check(plan is { IsValid: true, Tracks: 3 } && Mathf.Abs(plan.Crosswalk.To.X) < 0.01f, "a crosswalk leads square over the tracks");
        check(Over(-0.5f, 5.5f).Crosswalk is { From.Y: < -2.5f, To.Y: > 7.5f }, "it always reaches clear of the outer tracks");
        check(!Over(7, 10).IsValid, "one over no track is refused");
        network.Add(plan.Crosswalk);
        check(!Over(-4, 8, 2).IsValid && Over(-4, 8, 10).IsValid, "two do not overlap");
        var layout = CrosswalkLayout.Of(network, plan.Crosswalk);
        check(plan.Crosswalk.Meetings(network).All(m => new[] { -0.75f, 0.75f }.All(rail =>
            !layout.Pieces.Any(p => p.From < m.Along + rail && p.To > m.Along + rail))), "nothing lies on the rails");
        check(layout.RampBefore > 1f && layout.RampAfter > 1f, "ramps lead down at both ends");

        network.PlaceSignal(network.AnchorAt(new Vector2(0, 5), 1f), 0f, SignalType.Exit);
        check(plan.Crosswalk.Meetings(network).Count == 3, "a joint right on it does not matter");
        var branching = Lines(0);
        Lay(branching, new(0, 0), new(80, 10));
        check(!CrosswalkPlanner.Plan(branching, new(12, -4), 0f, new(12, 5), StationStyle.Modern).IsValid, "none leads over a switch");
    }

    private static void DeadEnds(Action<bool, string> check)
    {
        var network = Lines(0);
        var ends = network.DeadEnds().ToList();
        check(ends.Count == 2 && ends.All(e => TrackCurve.Direction(e.Heading).X * e.Node.Position.X > 0), "a track has a buffer stop at both ends");
        Lay(network, new(200, 0), new(300, 0));
        check(network.DeadEnds().Count() == 2, "where it goes on there is none");
        Lay(network, new(0, 0), new(80, 10));
        check(network.DeadEnds().Count() == 3, "a branch has its own");
        var tunnel = new TrackNetwork();
        tunnel.AddObstacle(new Rect2(-20, -10, 20, 20));
        tunnel.AddFixed(new TrackCurve(new Vector2(-15, 0), 0f, 45, 0f), default);
        check(tunnel.DeadEnds().Single().Node.Position.X > 0, "nor is there one where the track leaves the map");

        var fleet = new Fleet(new Interlocking(Lines(0)));
        TrackPosition On(float x) => fleet.Network.Find(new Vector2(x, 0), 1f)!.Value;
        check(fleet.FindProblem(On(190), [VehicleType.EsoOriginal]) != null && fleet.FindProblem(On(187), [VehicleType.EsoOriginal]) == null,
            "vehicles are not put into a buffer stop");
    }

    private static void Masts(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        Lay(network, new(-200, 0), new(200, 0), Catenary.Dc3kV);
        Vector2 SideOf(WireSupport support) => new(0, support.Feet.Single());
        var before = OverheadPlanner.Plan(network).Values.Single();
        float side = Mathf.Sign(SideOf(before.Supports[3]).Y);
        network.Add(Plan(network, new(-180, 0), new(180, side * 3), side, Modern).Platform!);
        var after = OverheadPlanner.Plan(network).Values.Single();
        check(after.Supports.Count == before.Supports.Count && after.Supports.Skip(1).SkipLast(1).All(s => Mathf.Sign(SideOf(s).Y) == -side),
            "masts move to the side without a platform");
        float at = -200 + after.Supports[3].Along;
        network.Add(CrosswalkPlanner.Plan(network, new(at, -4), 0f, new(at, 4), StationStyle.Modern).Crosswalk);
        check(OverheadPlanner.Plan(network).Values.Single().Supports.All(s => Mathf.Abs(-200 + s.Along - at) > Crosswalk.HalfWidth), "and out of the way of people");
    }
}
