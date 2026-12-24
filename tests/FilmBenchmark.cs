using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Map;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Measures the shots of the film view while a train runs through a station and woods. Run it alone:
/// godot-mono --path . --resolution 1920x1080 res://tests/FilmBenchmark.tscn
/// What stutters shows in the slowest frames, not in the average.
/// </summary>
public partial class FilmBenchmark : Node
{
    private Rid _viewport;
    private FleetView _trains = null!;
    private FilmView _film = null!;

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
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        DisplayServer.WindowSetVsyncMode(DisplayServer.VSyncMode.Disabled);
        OS.LowProcessorUsageMode = false;
        _viewport = GetViewport().GetViewportRid();
        RenderingServer.ViewportSetMeasureRenderTime(_viewport, true);
        var network = main.GetNode<TrackView>("Tracks").Network;
        _trains = main.GetNode<FleetView>("Trains");
        _film = main.GetNode<FilmView>("Film");
        // Two tracks across the map, eight more in the station.
        for (int i = 0; i < 10; i++)
        {
            float reach = i < 2 ? 1900f : 500f, z = i < 2 ? i * -10f : i * 6f;
            var pieces = Enumerable.Range(0, (int)(reach / 50f)).Select(k => new TrackCurve(new Vector2(-reach + k * 100f, z), 0f, 100f, 0f)).ToList();
            network.Build(TrackAnchor.Free(pieces[0].Start), TrackAnchor.Free(pieces[^1].End), pieces, new TrackEquipment(Catenary.Ac25kV, Etcs: true));
        }
        network.Add(PlatformPlanner.Plan(network, new(-150, 0), new(0, -3), new(150, 0), new(StationStyle.Modern, true, null)).Platform!);
        network.Add(BuildingPlanner.Plan(network, new(0, -30), BuildingKind.Town, 0).Building);
        var train = _trains.Fleet.Place(network.Find(new Vector2(-1500, 0), 2f)!.Value, true,
            [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee, VehicleType.Bpee, VehicleType.Bpee]);
        var plan = _trains.Fleet.Send(train, Destination.OnTrack(network, network.Find(new Vector2(1850, 0), 2f)!.Value));
        await Wait(1);
        GD.Print($"window {DisplayServer.WindowGetSize()}, {RenderingServer.GetVideoAdapterName()}, trip: {plan.Problem ?? "set"}");
        GD.Print($"{"shot",-24}{"fps",6}{"p10",6}{"p50",6}{"p99 ms",8}{"worst",8}{"gpu ms",8}{"draw ms",9}{"code ms",9}{"draws",7}{"k faces",9}{"kB/frame",9}{"GCs",5}{"km/h",6}{"cut ms",8}");
        _trains.TimeSpeed = 10;
        await Wait(3);
        _trains.TimeSpeed = 1;
        await Measure("from above", null, train);
        _film.Start(train);
        foreach (var shot in new[] { FilmShot.Cab, FilmShot.Chase, FilmShot.Side, FilmShot.Trackside, FilmShot.Drone })
            await Measure(shot.ToString(), shot, train);

        // The same picture with one thing less at a time, which shows what each costs.
        // Only with "-- parts", as it takes long.
        _trains.TimeSpeed = 0;
        var sun = main.GetNode<DirectionalLight3D>("Sun");
        foreach (var shot in OS.GetCmdlineUserArgs().Contains("parts") ? new[] { FilmShot.Cab, FilmShot.Chase } : [])
        {
            await Measure($"{shot}, standing", shot, train);
            sun.ShadowEnabled = false;
            await Measure("  no shadows", null, train);
            sun.ShadowEnabled = true;
            GetViewport().Msaa3D = Viewport.Msaa.Disabled;
            await Measure("  no MSAA", null, train);
            GetViewport().Msaa3D = Viewport.Msaa.Msaa4X;
            foreach (string part in new[] { "Vegetation", "Tracks", "Terrain", "Trains", "Stations", "Signals" })
            {
                if (main.GetNodeOrNull<Node3D>(part) is not { } node)
                    continue;
                node.Visible = false;
                await Measure($"  no {part}", null, train);
                node.Visible = true;
            }
        }
        _trains.TimeSpeed = 1;
        // As played: at the screen's own rate, without and with processor saving.
        DisplayServer.WindowSetVsyncMode(DisplayServer.VSyncMode.Enabled);
        foreach (bool isSaving in new[] { false, true })
            foreach (var shot in new[] { FilmShot.Chase, FilmShot.Cab })
            {
                await Measure($"{shot}, {(isSaving ? "saving" : "not saving")}", shot, train, () => OS.LowProcessorUsageMode = isSaving);
            }
    }

    private async Task Measure(string name, FilmShot? shot, Train train, Action? before = null)
    {
        if (shot is { } wanted)
            _film.Show(wanted);
        before?.Invoke();
        // The slowest frame of the change itself.
        double cut = 0;
        for (var since = Stopwatch.StartNew(); since.Elapsed.TotalSeconds < 0.4;)
        {
            double from = since.Elapsed.TotalMilliseconds;
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
            cut = Math.Max(cut, since.Elapsed.TotalMilliseconds - from);
        }
        double gpu = 0, draw = 0, code = 0;
        var times = new List<double>();
        long bytes = GC.GetTotalAllocatedBytes();
        int collections = GC.CollectionCount(0);
        var clock = Stopwatch.StartNew();
        double last = 0;
        while (clock.Elapsed.TotalSeconds < 1.5)
        {
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
            gpu += RenderingServer.ViewportGetMeasuredRenderTimeGpu(_viewport);
            draw += RenderingServer.ViewportGetMeasuredRenderTimeCpu(_viewport);
            code += Performance.GetMonitor(Performance.Monitor.TimeProcess) * 1000;
            double now = clock.Elapsed.TotalMilliseconds;
            times.Add(now - last);
            last = now;
        }
        double seconds = clock.Elapsed.TotalSeconds;
        int frames = times.Count;
        if (OS.GetCmdlineUserArgs().FirstOrDefault(p => p.StartsWith('/')) is { } folder)
            GetViewport().GetTexture().GetImage().SavePng($"{folder}/bench_{name.Replace(' ', '_').Replace(",", "")}.png");
        times.Sort();
        GD.Print($"{name,-24}{frames / seconds,6:0}{times[frames / 10],6:0.0}{times[frames / 2],6:0.0}{times[(int)(frames * 0.99)],8:0.0}{times[^1],8:0.0}{gpu / frames,8:0.0}{draw / frames,9:0.0}{code / frames,9:0.0}"
            + $"{Performance.GetMonitor(Performance.Monitor.RenderTotalDrawCallsInFrame),7:0}{Performance.GetMonitor(Performance.Monitor.RenderTotalPrimitivesInFrame) / 1000,9:0}"
            + $"{(GC.GetTotalAllocatedBytes() - bytes) / 1024.0 / frames,9:0.0}{GC.CollectionCount(0) - collections,5}{train.Speed * 3.6f,6:0}{cut,8:0.0}");
    }

    private async Task Wait(double seconds) =>
        await ToSignal(GetTree().CreateTimer(seconds), SceneTreeTimer.SignalName.Timeout);
}
