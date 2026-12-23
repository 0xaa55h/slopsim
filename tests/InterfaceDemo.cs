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
        foreach (var (key, name) in new[] { (Key.T, "lay"), (Key.N, "signals"), (Key.C, "routes"), (Key.B, "platforms"), (Key.X, "remove"), (Key.L, "planner") })
        {
            Tap(key);
            await Shoot(name);
        }
        await Press("Vehicle3");
        await Press("Vehicle5");
        await Press("Vehicle5");
        await Shoot("planner_train");
        foreach (string press in new[] { "ClearTrain", "Vehicle6", "Vehicle7", "Vehicle7", "Vehicle7" })
            await Press(press);
        await Shoot("planner_express");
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
        ((BaseButton)_main.GetNode("TrackPanel").FindChild(button, true, false)).EmitSignal(BaseButton.SignalName.Pressed);
        await Wait(0.05);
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
