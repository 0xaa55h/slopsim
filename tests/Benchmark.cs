using System;
using System.Diagnostics;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>
/// Measures a large electrified station with the frame rate uncapped. Run it alone:
/// godot-mono --path . --resolution 1920x1080 res://tests/Benchmark.tscn
/// </summary>
public partial class Benchmark : Node
{
    private Node _main = null!;
    private Rid _viewport;

    public override async void _Ready()
    {
        try
        {
            await Run();
        }
        catch (Exception e)
        {
            GD.PrintErr(e);
        }
        GetTree().Quit();
    }

    private async Task Run()
    {
        _main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(_main);
        DisplayServer.WindowSetVsyncMode(DisplayServer.VSyncMode.Disabled);
        _viewport = GetViewport().GetViewportRid();
        RenderingServer.ViewportSetMeasureRenderTime(_viewport, true);
        var network = _main.GetNode<TrackView>("Tracks").Network;
        var rig = _main.GetNode<CameraRig>("CameraRig");
        await Wait(1.0);
        GD.Print($"window {DisplayServer.WindowGetSize()}, {RenderingServer.GetVideoAdapterName()}");
        GD.Print($"{"case",-28}{"fps",7}{"gpu ms",9}{"cpu ms",9}{"draws",8}{"kB/frame",10}");
        OS.LowProcessorUsageMode = false;
        await Measure("empty map");

        BuildStation(network);
        await Wait(0.5);
        GD.Print($"-- {network.Segments.Count} segments, all with catenary");
        await Measure("station");
        rig.ZoomBy(100);
        await Wait(0.8);
        await Measure("station, zoomed out");
        rig.ZoomBy(-100);
        await Wait(0.8);
        await Measure("station, zoomed in");
        rig.ZoomBy(11);
        await Wait(0.8);

        GetViewport().Msaa3D = Viewport.Msaa.Disabled;
        await Measure("station, no MSAA");
        GetViewport().Msaa3D = Viewport.Msaa.Msaa2X;
        await Measure("station, 2x MSAA");
        GetViewport().Msaa3D = Viewport.Msaa.Msaa4X;
        var terrain = _main.GetNode<Node3D>("Terrain");
        terrain.Visible = false;
        await Measure("station, no ground");
        terrain.Visible = true;

        foreach (var (key, name) in new[] { (Key.T, "laying, still mouse"), (Key.X, "removing, still mouse") })
        {
            using (var press = new InputEventKey { Keycode = key, Pressed = true })
                GetViewport().PushInput(press);
            var at = GetViewport().GetCamera3D().UnprojectPosition(new Vector3(10, 0, 0));
            using (var move = new InputEventMouseMotion { Position = at, GlobalPosition = at })
                GetViewport().PushInput(move);
            await Measure(name);
        }

        await Redraws("still mouse over a tool");
        using (var escape = new InputEventKey { Keycode = Key.Escape, Pressed = true })
            GetViewport().PushInput(escape);
        await Redraws("nothing happening");
        // Standing trains, one of them selected, and the list of vehicles.
        var fleet = _main.GetNode<Trains.FleetView>("Trains").Fleet;
        var place = network.Find(new Vector2(10, 0), 5f)!.Value;
        fleet.Place(place, true, [Trains.VehicleType.EsoCeskeDrahy, Trains.VehicleType.Bpee]);
        _main.GetNode<TrackPanel>("TrackPanel").ToggleRoster();
        foreach (bool pressed in new[] { true, false })
        {
            var on = GetViewport().GetCamera3D().UnprojectPosition(TrackMesher.ToWorld(fleet.StancesOf(fleet.Trains.Values.First())[0].Middle));
            using (var move = new InputEventMouseMotion { Position = on, GlobalPosition = on })
                GetViewport().PushInput(move);
            using var click = new InputEventMouseButton { Position = on, GlobalPosition = on, ButtonIndex = MouseButton.Left, Pressed = pressed };
            GetViewport().PushInput(click);
        }
        await Wait(0.2);
        await Redraws($"windows open ({_main.GetNode<TrackPanel>("TrackPanel").Info.Visible})");

        var clock = Stopwatch.StartNew();
        for (int i = 0; i < 5; i++)
            network.Build([Job(new Vector2(-900, 200 + i * 20), new Vector2(-800, 200 + i * 20))], default);
        GD.Print($"one edit: {clock.Elapsed.TotalMilliseconds / 5:0.0} ms");
        clock.Restart();
        for (int i = 0; i < 5; i++)
        {
            var at = new Vector2(-700 + i * 60, 420);
            network.ChangePlants(Map.PlantPlanner.PlanMany(network, [], null, at, 50f), [], i > 0);
        }
        GD.Print($"one stroke of trees, 50 m wide: {clock.Elapsed.TotalMilliseconds / 5:0.0} ms, {network.Planted.Count} trees");
    }

    private static TrackJob Job(Vector2 from, Vector2 to) =>
        new(TrackAnchor.Free(from), TrackAnchor.Free(to), [TrackCurve.Straight(from, to)]);

    /// <summary>Ten tracks of 1.2 km: straights in the middle, bends towards both ends.</summary>
    private static void BuildStation(TrackNetwork network)
    {
        var equipment = new TrackEquipment(Catenary.Ac25kV, Etcs: true);
        var pieces = Enumerable.Range(0, 10).Select(i =>
        {
            var curves = new System.Collections.Generic.List<TrackCurve>();
            var at = new Vector2(-600, (i - 5) * 6);
            float heading = 0f;
            for (int k = 0; k < 12; k++)
            {
                var curve = new TrackCurve(at, heading, 100f, k is 1 or 9 ? 1 / 900f : k is 2 or 10 ? -1 / 900f : 0f);
                curves.Add(curve);
                (at, heading) = (curve.End, curve.EndHeading);
            }
            return new TrackJob(TrackAnchor.Free(curves[0].Start), TrackAnchor.Free(at), curves);
        }).ToList();
        network.Build(pieces, equipment);
    }

    /// <summary>How often the screen is drawn in normal play.</summary>
    private async Task Redraws(string name)
    {
        DisplayServer.WindowSetVsyncMode(DisplayServer.VSyncMode.Enabled);
        OS.LowProcessorUsageMode = (bool)ProjectSettings.GetSetting("application/run/low_processor_mode", false);
        await Wait(0.8);
        int before = Engine.GetFramesDrawn();
        await Wait(2);
        GD.Print($"{name}: {(Engine.GetFramesDrawn() - before) / 2.0:0} redraws per second");
    }

    private async Task Measure(string name)
    {
        await Wait(0.4);
        double gpu = 0, cpu = 0;
        int frames = 0;
        long bytes = GC.GetTotalAllocatedBytes();
        var clock = Stopwatch.StartNew();
        while (clock.Elapsed.TotalSeconds < 1.5)
        {
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
            gpu += RenderingServer.ViewportGetMeasuredRenderTimeGpu(_viewport);
            cpu += RenderingServer.ViewportGetMeasuredRenderTimeCpu(_viewport) + Performance.GetMonitor(Performance.Monitor.TimeProcess) * 1000;
            frames++;
        }
        double seconds = clock.Elapsed.TotalSeconds;
        double kilobytes = (GC.GetTotalAllocatedBytes() - bytes) / 1024.0 / frames;
        double draws = Performance.GetMonitor(Performance.Monitor.RenderTotalDrawCallsInFrame);
        GD.Print($"{name,-28}{frames / seconds,7:0}{gpu / frames,9:0.00}{cpu / frames,9:0.00}{draws,8:0}{kilobytes,10:0.0}");
    }

    private async Task Wait(double seconds) =>
        await ToSignal(GetTree().CreateTimer(seconds), SceneTreeTimer.SignalName.Timeout);
}
