using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Measures the largest station there is with the frame rate uncapped: views from near to far, and
/// the mouse moving while a trip is planned. Run it alone:
/// godot-mono --path . --resolution 1920x1080 res://tests/JihlavaBenchmark.tscn
/// </summary>
public partial class JihlavaBenchmark : Node
{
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
        var clock = Stopwatch.StartNew();
        var demo = new JihlavaDemo();
        AddChild(demo);
        var main = demo.GetChild(0);
        GD.Print($"loaded in {clock.Elapsed.TotalMilliseconds:0} ms");
        OS.LowProcessorUsageMode = false;
        DisplayServer.WindowSetVsyncMode(DisplayServer.VSyncMode.Disabled);
        _viewport = GetViewport().GetViewportRid();
        RenderingServer.ViewportSetMeasureRenderTime(_viewport, true);
        var rig = main.GetNode<CameraRig>("CameraRig");
        var fleet = main.GetNode<FleetView>("Trains").Fleet;
        var overheads = main.GetNode<TrackView>("Tracks").Overheads.Values;
        GD.Print($"{overheads.Sum(l => l.Supports.Count(s => s.HasBeam))} gantries, {overheads.Sum(l => l.Supports.Sum(s => s.Feet.Count))} masts");

        Pace();
        GD.Print($"{"case",-28}{"fps",7}{"worst ms",10}{"gpu ms",9}{"cpu ms",9}{"draws",8}{"k tris",8}");
        foreach (float size in new[] { 60f, 190f, 320f, 600f, 1000f })
        {
            rig.JumpTo(new Vector3(-40, 0, -150), size);
            await Wait(1);
            await Measure($"{size:0} m high");
        }

        // A trip for a train in the station, with the mouse going to and fro over the tracks.
        rig.JumpTo(new Vector3(-40, 0, -150), 190f);
        await Wait(1);
        foreach (string icon in new[] { "362_cd", "754_cd" })
        {
            var train = fleet.Trains.Values.First(t => t.Vehicles[0].Icon == icon);
            var on = TrackMesher.ToWorld(fleet.StancesOf(train)[0].Middle, 2f);
            Move(on);
            foreach (bool pressed in new[] { true, false })
                Click(on, pressed);
            await Wait(0.2);
            using (var press = new InputEventKey { Keycode = Key.J, Pressed = true })
                GetViewport().PushInput(press);
            float turn = 0f;
            await Measure($"planning for {icon}", () => Move(new Vector3(-40 + 60 * Mathf.Sin(turn += 0.13f), 0, -150 + 60 * Mathf.Cos(turn * 0.37f))));
            using (var escape = new InputEventKey { Keycode = Key.Escape, Pressed = true })
                GetViewport().PushInput(escape);
            var station = main.GetNode<TrackView>("Tracks").Network;
            var times = new List<double>();
            for (int i = 0; i < 60; i++)
            {
                var place = station.Find(new Vector2(-40 + 60 * Mathf.Sin(i), -150 + 60 * Mathf.Cos(i * 0.37f)), 10f);
                if (place is not { } spot)
                    continue;
                clock.Restart();
                fleet.PlanTrip(train, Destination.OnTrack(station, spot));
                times.Add(clock.Elapsed.TotalMilliseconds);
            }
            GD.Print($"  one plan: {times.Average():0.0} ms, at most {times.Max():0.0} ms");
        }
        clock.Restart();
        var control = main.GetNode<Signals.SignalView>("Signals").Interlocking;
        for (int i = 0; i < 10; i++)
            control.MarkOccupied([control.Network.Segments.Keys.First()], i % 2 == 0);
        GD.Print($"one change of signals: {clock.Elapsed.TotalMilliseconds / 10:0.0} ms");
        rig.JumpTo(new Vector3(-40, 0, -150), 190f);
        for (int i = 0; i < 4; i++)
        {
            clock.Restart();
            fleet.Advance(0.02f);
            GD.Print($"one step of the trains: {clock.Elapsed.TotalMilliseconds:0.0} ms");
        }
        using (var fast = new InputEventMouseMotion { Position = Vector2.One, GlobalPosition = Vector2.One })
            GetViewport().PushInput(fast);
        await Measure("a train arriving", null, 6);
        Pace();
    }

    /// <summary>The same work every time, to tell a slower game from a busier computer.</summary>
    private static void Pace()
    {
        var clock = Stopwatch.StartNew();
        double sum = 0;
        for (int i = 0; i < 20_000_000; i++)
            sum += Math.Sqrt(i);
        GD.Print($"pace of the computer: {clock.Elapsed.TotalMilliseconds:0} ms for the same work{(sum < 0 ? "!" : "")}");
    }

    private Vector2 OnScreen(Vector3 at) => GetViewport().GetCamera3D().UnprojectPosition(at);

    private void Move(Vector3 at)
    {
        using var move = new InputEventMouseMotion { Position = OnScreen(at), GlobalPosition = OnScreen(at) };
        GetViewport().PushInput(move);
    }

    private void Click(Vector3 at, bool pressed)
    {
        using var click = new InputEventMouseButton { Position = OnScreen(at), GlobalPosition = OnScreen(at), ButtonIndex = MouseButton.Left, Pressed = pressed };
        GetViewport().PushInput(click);
    }

    private async Task Measure(string name, Action? each = null, double seconds = 2)
    {
        double gpu = 0, cpu = 0, worst = 0;
        int frames = 0;
        var clock = Stopwatch.StartNew();
        double last = 0;
        while (clock.Elapsed.TotalSeconds < seconds)
        {
            each?.Invoke();
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
            gpu += RenderingServer.ViewportGetMeasuredRenderTimeGpu(_viewport);
            cpu += RenderingServer.ViewportGetMeasuredRenderTimeCpu(_viewport);
            worst = Math.Max(worst, clock.Elapsed.TotalMilliseconds - last);
            last = clock.Elapsed.TotalMilliseconds;
            frames++;
        }
        GD.Print($"{name,-28}{frames / clock.Elapsed.TotalSeconds,7:0}{worst,10:0.0}{gpu / frames,9:0.0}{cpu / frames,9:0.0}"
            + $"{Performance.GetMonitor(Performance.Monitor.RenderTotalDrawCallsInFrame),8:0}{Performance.GetMonitor(Performance.Monitor.RenderTotalPrimitivesInFrame) / 1000,8:0}");
    }

    private async Task Wait(double seconds) => await ToSignal(GetTree().CreateTimer(seconds), SceneTreeTimer.SignalName.Timeout);
}
