using System;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Ui;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// The interface with every tool and window, and vehicles being joined. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/InterfaceDemo.tscn -- /some/folder
/// </summary>
public partial class InterfaceDemo : Node
{
    private Node _main = null!;
    private CameraRig _rig = null!;
    private string? _folder;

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
        // Screenshots wait for frames that would otherwise not be drawn.
        OS.LowProcessorUsageMode = false;
        _main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(_main);
        _rig = _main.GetNode<CameraRig>("CameraRig");
        _folder = OS.GetCmdlineUserArgs().FirstOrDefault();
        var network = _main.GetNode<TrackView>("Tracks").Network;
        var fleet = _main.GetNode<FleetView>("Trains").Fleet;
        void Lay(Vector2 from, Vector2 to)
        {
            var (start, end) = (network.AnchorAt(from, 1f), network.AnchorAt(to, 1f));
            network.Build(start, end, TrackPlanner.Plan(network, start, end).Curves, new TrackEquipment(Catenary.Dc3kV));
        }
        Lay(new(-400, 0), new(400, 0));
        Lay(new(-150, 12), new(150, 12));
        Lay(new(-150, 12), new(-260, 0));
        Lay(new(150, 12), new(260, 0));
        network.PlaceSignal(network.AnchorAt(new Vector2(40, 0), 1f), 0f, SignalType.Exit);
        Train Place(Vector2 at, bool forward, params VehicleType[] vehicles) => fleet.Place(network.Find(at, 1f)!.Value, forward, vehicles);
        var express = Place(new(-60, 0), true, VehicleType.EsoRegioJet, VehicleType.Bpee, VehicleType.Bpee, VehicleType.Bpee);
        var wagons = Place(new(10, 12), true, VehicleType.Bpee, VehicleType.Bpee);
        var diesel = Place(new(80, 12), false, VehicleType.BrejlovecCeskeDrahy);
        Place(new(200, 0), true, VehicleType.EsoOriginal);

        await Shoot("idle");
        // An electric train without a wire, a class 163 under 25 kV and a diesel, which needs neither.
        foreach (var (z, wire) in new[] { (-24, default), (-36, Catenary.Ac25kV) })
        {
            var (start, end) = (network.AnchorAt(new(-150, z), 1f), network.AnchorAt(new(150, z), 1f));
            network.Build(start, end, TrackPlanner.Plan(network, start, end).Curves, new TrackEquipment(wire));
        }
        var dead = new[]
        {
            Place(new(-10, -24), true, VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee), Place(new(60, -24), true, VehicleType.BrejlovecWhiteCabs),
            Place(new(20, -36), true, VehicleType.PershingGreen), Place(new(50, -36), true, VehicleType.EsoOriginal),
        };
        _rig.JumpTo(new Vector3(15, 0, -20));
        await Wait(0.6);
        await Shoot("no_power");
        _rig.ZoomBy(12);
        await Wait(0.8);
        await Shoot("no_power_far");
        _rig.ZoomBy(-12);
        _rig.JumpTo(Vector3.Zero);
        foreach (var train in dead)
            fleet.Remove(train.Id);
        network.Undo();
        network.Undo();
        await Wait(0.8);
        foreach (var (key, name) in new[] { (Key.T, "lay"), (Key.N, "signals"), (Key.C, "routes"), (Key.B, "platforms"), (Key.X, "remove"), (Key.L, "planner") })
        {
            Tap(key);
            await Shoot(name);
        }
        foreach (string press in new[] { "KindElectric1", "Vehicle754_cd", "Family1", "Vehiclebpee_cd", "Vehiclebpee_cd" })
            await Press(press);
        await Shoot("planner_train");
        await Press("Family0");
        await Press("KindElectric0");
        await Hover("Vehicle362_cd");
        await Shoot("tooltip_livery");
        await Press("ModelElectric1");
        await Hover("ModelElectric1");
        await Shoot("tooltip_model");
        await Press("Family1");
        await Press("KindPassenger1");
        await Shoot("planner_freight");
        await Press("KindPassenger0");
        foreach (string press in new[]
        {
            "ClearTrain", "Family0", "KindElectric0", "ModelElectric2", "Vehicle384_cd", "Family1", "ModelPassenger1", "Vehiclebmpz_cd", "Vehiclebmpz_cd", "Vehiclebmpz_cd",
        })
            await Press(press);
        await Shoot("planner_express");
        foreach (string press in new[] { "ClearTrain", "Family0", "KindElectric2", "Vehicle810_cd", "ModelRailcar1", "Vehicle814_cd", "ModelRailcar2", "Vehicle8142_cd" })
            await Press(press);
        await Shoot("planner_units");
        Tap(Key.N);
        await Wait(0.2);
        await Hover("Signal3");
        await Shoot("tooltip_signal");
        Tap(Key.Escape);
        Tap(Key.F);
        await Shoot("roster");
        await Press($"Row{express.Cars[2].Id}");
        await Shoot("roster_picked");
        await Press("Uncouple1");
        await Shoot("uncoupled");
        Tap(Key.F);
        Tap(Key.Escape);
        _rig.JumpTo(new Vector3(40, 0, 10));
        await Wait(0.5);
        await Click(new(80, 12));
        Tap(Key.U);
        Point(new(10, 12));
        await Shoot("coupling");
        await Click(new(10, 12));
        await Shoot("under_way");
        for (int i = 0; i < 600 && diesel.Trip != null; i++)
            fleet.Advance(0.1f);
        await Shoot("coupled");
        GD.Print($"diesel: {diesel.Notice}, {diesel.Cars.Count} vehicles");
        await Click(new(40, 2.5f));
        await Shoot("signal");
        FindChildren("*", "", true, false).OfType<InfoPanel>().First().Refuse("Vlak 1 už by před ním nestihl zastavit");
        await Shoot("signal_refused");
        if (_folder != null)
            GetTree().Quit(diesel.Cars.Count == 3 ? 0 : 1);
    }

    private async Task Wait(double seconds) => await ToSignal(GetTree().CreateTimer(seconds), SceneTreeTimer.SignalName.Timeout);

    private async Task Shoot(string name)
    {
        await Wait(0.3);
        if (_folder == null)
            return;
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        GetViewport().GetTexture().GetImage().SavePng($"{_folder}/ui_{name}.png");
    }

    private async Task Press(string button)
    {
        var target = (BaseButton)_main.GetNode("TrackPanel").FindChild(button, true, false);
        // The signal alone does not mark one of several choices.
        if (target.ButtonGroup != null)
            target.ButtonPressed = true;
        target.EmitSignal(BaseButton.SignalName.Pressed);
        await Wait(0.05);
    }

    /// <summary>Points at a button for long enough that its tooltip appears.</summary>
    private async Task Hover(string button)
    {
        var target = (Control)_main.GetNode("TrackPanel").FindChild(button, true, false);
        var at = GetViewport().GetFinalTransform() * target.GetGlobalRect().GetCenter();
        foreach (var from in new[] { new Vector2(3f, 3f), Vector2.Zero })
        {
            Send(new InputEventMouseMotion { Position = at + from, GlobalPosition = at + from });
            await Wait(0.1);
        }
        await Wait(0.9);
    }

    private Vector2 Point(Vector2 ground)
    {
        var at = GetViewport().GetFinalTransform() * _rig.GetNode<Camera3D>("Camera").UnprojectPosition(TrackMesher.ToWorld(ground));
        Send(new InputEventMouseMotion { Position = at, GlobalPosition = at });
        return at;
    }

    private async Task Click(Vector2 ground)
    {
        var at = Point(ground);
        foreach (bool pressed in new[] { true, false })
        {
            await Wait(0.05);
            Send(new InputEventMouseButton { Position = at, GlobalPosition = at, ButtonIndex = MouseButton.Left, Pressed = pressed });
        }
        await Wait(0.05);
    }

    private static void Tap(Key key)
    {
        foreach (bool pressed in new[] { true, false })
            Send(new InputEventKey { Keycode = key, PhysicalKeycode = key, Pressed = pressed });
    }

    private static void Send(InputEvent @event)
    {
        using (@event)
            Input.ParseInputEvent(@event);
    }
}
