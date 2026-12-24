using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// A station with a yard beside it, to play with. Given a folder it shunts a little by itself,
/// saves screenshots and quits: godot-mono --path . res://tests/YardDemo.tscn -- /some/folder
/// </summary>
public partial class YardDemo : Node
{
    private const float East = 0f;
    private const float West = Mathf.Pi;

    private static readonly TrackEquipment Wired = new(Catenary.Dc3kV), Bare = new(Sleepers: Sleepers.Wood);

    private TrackNetwork _network = null!;

    public override async void _Ready()
    {
        try
        {
            await Run();
        }
        catch (Exception e)
        {
            GD.PushError(e.ToString());
            GetTree().Quit(1);
        }
    }

    private async Task Run()
    {
        var folder = OS.GetCmdlineUserArgs().FirstOrDefault();
        // Screenshots wait for frames that would otherwise not be drawn.
        if (folder != null)
            OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;
        var interlocking = main.GetNode<SignalView>("Signals").Interlocking;
        var fleet = main.GetNode<FleetView>("Trains").Fleet;

        LayTrack();
        var sidings = PlaceSignals();
        var platform = PlatformPlanner.Plan(_network, new(-110, 0), new(0, -1), new(110, -9), new(StationStyle.Modern, true, null));
        if (platform.IsValid)
            _network.Add(platform.Platform!);
        else
            GD.PushError($"Platform: {platform.Problem}");
        foreach (var (place, kind) in new[] { (new Vector2(0, -26), BuildingKind.Town), (new Vector2(-440, 26), BuildingKind.SignalBox) })
        {
            var plan = BuildingPlanner.Plan(_network, place, kind, 0);
            if (plan.Problem == null)
                _network.Add(plan.Building);
            else
                GD.PushError($"{kind}: {plan.Problem}");
        }

        fleet.Place(At(20, -10), true, [VehicleType.Orchestrion, VehicleType.Trailer010]);
        fleet.Place(At(-1000, 0), true, [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee, VehicleType.Bpee]);
        fleet.Place(At(120, 10), true, [VehicleType.FlatWagon, VehicleType.FlatWagon, VehicleType.OpenWagon]);
        var wagons = fleet.Place(At(60, 15), true, [VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.OpenWagon]);
        var shunter = fleet.Place(At(0, 25), false, [VehicleType.Kocour]);
        fleet.Place(At(60, 25), false, [VehicleType.KocourRebuilt]);

        var rig = main.GetNode<CameraRig>("CameraRig");
        rig.JumpTo(new Vector3(-60, 0, 10), 150f);
        if (folder == null)
            return;

        async Task Shoot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.6), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folder}/yard_{name}.png");
        }
        // Until the train arrives. Tells what the siding's signal showed on the way.
        void Drive(Train train, TripPlan plan, TrackSignal signal)
        {
            GD.Print($"plan: {plan.Problem ?? "valid"}");
            var shown = new List<string>();
            for (int i = 0; i < 6000 && train.Trip != null; i++)
            {
                fleet.Advance(0.1f);
                if (interlocking.AspectOf(signal).Describe() is var aspect && shown.LastOrDefault() != aspect)
                    shown.Add(aspect);
            }
            GD.Print($"{train.Notice ?? train.Trip?.Problem}, {train.Cars.Count} vehicles; signal: {string.Join(", ", shown)}");
        }

        await Shoot("start");
        rig.JumpTo(new Vector3(0, 0, 5), 520f);
        await Shoot("whole");
        var away = fleet.Send(shunter, Destination.Joint(_network.AnchorAt(new Vector2(-560, 10), 1f).NodeId!.Value));
        for (int i = 0; i < 10; i++)
            fleet.Advance(0.1f);
        rig.JumpTo(new Vector3(-40, 0, 20), 45f);
        await Shoot("white");
        Drive(shunter, away, sidings[3]);
        rig.JumpTo(new Vector3(-500, 0, 10), 90f);
        await Shoot("headshunt");
        Drive(shunter, fleet.Send(shunter, fleet.PlanCoupling(shunter, wagons).Destination), sidings[1]);
        rig.JumpTo(new Vector3(20, 0, 15), 90f);
        await Shoot("coupled");
        Drive(shunter, fleet.Send(shunter, Destination.Joint(_network.AnchorAt(new Vector2(1400, 0), 1f).NodeId!.Value)), sidings[5]);
        GetTree().Quit();
    }

    /// <summary>Tracks that lie side by side come first, then what joins them.</summary>
    private void LayTrack()
    {
        Lay(new(-1400, 0), new(1400, 0), Wired);
        Lay(new(-400, -10), new(400, -10), Wired);
        Lay(new(-500, 0), new(-400, -10), Wired);
        Lay(new(400, -10), new(500, 0), Wired);

        // The first siding goes on west as a headshunt.
        Lay(new(-560, 10), new(330, 10), Bare);
        Lay(new(-210, 15), new(210, 15), Bare);
        Lay(new(-130, 20), new(130, 20), Bare);
        Lay(new(-50, 25), new(150, 25), Bare);
        Lay(new(-430, 0), new(-330, 10), Bare);
        Lay(new(330, 10), new(430, 0), Bare);
        Lay(new(-285, 10), new(-210, 15), Bare);
        Lay(new(210, 15), new(285, 10), Bare);
        Lay(new(-205, 15), new(-130, 20), Bare);
        Lay(new(130, 20), new(205, 15), Bare);
        Lay(new(-125, 20), new(-50, 25), Bare);
    }

    /// <returns>The shunting signals: those of the four sidings to the west, then to the east.</returns>
    private List<TrackSignal> PlaceSignals()
    {
        Signal(-700, 0, East, SignalType.Entry);
        Signal(700, 0, West, SignalType.Entry);
        Signal(370, 0, East, SignalType.Exit);
        Signal(390, -10, East, SignalType.Exit);
        Signal(-370, 0, West, SignalType.Exit);
        Signal(-390, -10, West, SignalType.Exit);
        // Between the yard and the main track.
        Signal(320, 10, East, SignalType.Exit);
        Signal(-365, 6, West, SignalType.Exit);
        Signal(-340, 10, East, SignalType.Shunting);
        return
        [
            Signal(-200, 10, West, SignalType.Shunting), Signal(-120, 15, West, SignalType.Shunting),
            Signal(-45, 20, West, SignalType.Shunting), Signal(-45, 25, West, SignalType.Shunting),
            Signal(200, 10, East, SignalType.Shunting), Signal(125, 15, East, SignalType.Shunting), Signal(120, 20, East, SignalType.Shunting),
        ];
    }

    private TrackPosition At(float x, float z) => _network.Find(new Vector2(x, z), 2.4f)!.Value;

    private TrackSignal Signal(float x, float z, float heading, SignalType type)
    {
        var at = At(x, z);
        return _network.PlaceSignal(_network.AnchorAt(_network.Segments[at.SegmentId].Curve.PointAt(at.Distance), 1f), heading, type);
    }

    private void Lay(Vector2 from, Vector2 to, TrackEquipment equipment)
    {
        var (start, end) = (_network.AnchorAt(from, 1f), _network.AnchorAt(to, 1f));
        var plan = TrackPlanner.Plan(_network, start, end);
        if (plan.IsValid)
            _network.Build(start, end, plan.Curves, equipment);
        else
            GD.PushError($"{from} to {to}: {plan.Problem}");
    }
}
