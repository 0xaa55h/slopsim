using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// A modern and an old station to look at. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/StationDemo.tscn -- /some/folder
/// </summary>
public partial class StationDemo : Node
{
    private TrackNetwork _network = null!;

    public override async void _Ready()
    {
        try
        {
            await Run();
        }
        catch (System.Exception e)
        {
            GD.PushError(e.ToString());
            GetTree().Quit(1);
        }
    }

    private async System.Threading.Tasks.Task Run()
    {
        // Screenshots wait for frames that would otherwise not be drawn.
        OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;

        // The modern one: three tracks that end here, with platforms between and beside them.
        var wired = new TrackEquipment(Catenary.Dc3kV);
        foreach (float z in new[] { -60f, -50f, -40f })
            Lay(new(-120, z), new(160, z), wired);
        Platform(new(-110, -60), new(60, -51), 1, new(StationStyle.Modern, true, null));
        Platform(new(-110, -50), new(60, -41), 1, new(StationStyle.Modern, false, null));
        Platform(new(-110, -40), new(60, -33), 1, new(StationStyle.Modern, true, 4.5f));
        Crosswalk(new(-60, -64), new(-60, -36), StationStyle.Modern);
        _network.PlaceSignal(_network.AnchorAt(new Vector2(62, -50), 1f), 0f, SignalType.Exit);

        foreach (var (x, type) in new[] { (10f, SignalType.Entry), (18f, SignalType.Block), (26f, SignalType.Distant), (34f, SignalType.Shunting) })
            _network.PlaceSignal(_network.AnchorAt(new Vector2(x, -60), 1f), 0f, type);

        // The old one: tracks close together, narrow gravel platforms.
        var old = new TrackEquipment(Sleepers: Sleepers.Wood);
        foreach (float z in new[] { 0f, 5f, 10f })
            Lay(new(-90, z), new(120, z), old);
        Platform(new(-80, 0), new(60, -4), -1, new(StationStyle.Old, false, null));
        Platform(new(-60, 0), new(60, 3), 1, new(StationStyle.Old, false, null));
        Platform(new(-60, 5), new(60, 8), 1, new(StationStyle.Old, false, null));
        Crosswalk(new(-20, -4), new(-20, 8), StationStyle.Old);

        // Round a curve.
        Lay(new(-100, 60), new(0, 60), wired);
        Lay(new(0, 60), new(120, 85), wired);
        Platform(new(-20, 60), new(80, 85), -1, new(StationStyle.Modern, true, 4.5f));

        var fleet = main.GetNode<FleetView>("Trains").Fleet;
        fleet.Place(_network.Find(new Vector2(-15, -50), 1f)!.Value, true, [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee]);
        fleet.Place(_network.Find(new Vector2(30, 10), 1f)!.Value, true, [VehicleType.EsoOriginal, VehicleType.Bpee]);
        fleet.Place(_network.Find(new Vector2(35, 63.3f), 6f)!.Value, true, [VehicleType.EsoRegioJet, VehicleType.Bpee]);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        var rig = main.GetNode<CameraRig>("CameraRig");
        rig.JumpTo(new Vector3(-30, 0, -45));
        await Shoot($"{folders[0]}/station_game.png");
        rig.ZoomBy(-6);
        rig.JumpTo(new Vector3(-20, 0, 4));
        await Shoot($"{folders[0]}/station_game_old.png");

        // Signals below the roof, and a mast about to be removed.
        var near = new Camera3D { Fov = 40f };
        AddChild(near);
        near.LookAtFromPosition(new Vector3(42, 4f, -68), new Vector3(20, 2.6f, -58));
        near.MakeCurrent();
        await Shoot($"{folders[0]}/station_signals.png");
        rig.GetNode<Camera3D>("Camera").MakeCurrent();
        near.QueueFree();
        // The tool at work.
        rig.JumpTo(new Vector3(130, 0, 5));
        var view = rig.GetNode<Camera3D>("Camera");
        async System.Threading.Tasks.Task Use(Key key, Vector2 start, Vector2 end, string name)
        {
            using (var press = new InputEventKey { Keycode = key, PhysicalKeycode = key, Pressed = true })
                Input.ParseInputEvent(press);
            await ToSignal(GetTree().CreateTimer(0.3), SceneTreeTimer.SignalName.Timeout);
            foreach (var place in new[] { start, end })
            {
                var at = GetViewport().GetFinalTransform() * view.UnprojectPosition(TrackMesher.ToWorld(place));
                Input.ParseInputEvent(new InputEventMouseMotion { Position = at, GlobalPosition = at });
                await ToSignal(GetTree().CreateTimer(0.1), SceneTreeTimer.SignalName.Timeout);
                if (place == start)
                    foreach (bool pressed in new[] { true, false })
                        Input.ParseInputEvent(new InputEventMouseButton { Position = at, GlobalPosition = at, ButtonIndex = MouseButton.Left, Pressed = pressed });
            }
            await Shoot($"{folders[0]}/station_{name}.png");
        }
        await Use(Key.B, new(75, -3), new(112, -3), "tool_platform");
        await Use(Key.M, new(90, -4), new(90, 13), "tool_crosswalk");

        // A train sent to a platform: how it would stand there, and that it does.
        var arriving = fleet.Place(_network.Find(new Vector2(110, -40), 1f)!.Value, false, [VehicleType.EsoRegioJet, VehicleType.Bpee]);
        rig.ZoomBy(3);
        rig.JumpTo(new Vector3(20, 0, -40));
        await ToSignal(GetTree().CreateTimer(0.8), SceneTreeTimer.SignalName.Timeout);
        async System.Threading.Tasks.Task Point(Vector2 place, bool clicks)
        {
            var at = GetViewport().GetFinalTransform() * view.UnprojectPosition(TrackMesher.ToWorld(place));
            Input.ParseInputEvent(new InputEventMouseMotion { Position = at, GlobalPosition = at });
            await ToSignal(GetTree().CreateTimer(0.1), SceneTreeTimer.SignalName.Timeout);
            if (clicks)
                foreach (bool pressed in new[] { true, false })
                    Input.ParseInputEvent(new InputEventMouseButton { Position = at, GlobalPosition = at, ButtonIndex = MouseButton.Left, Pressed = pressed });
            await ToSignal(GetTree().CreateTimer(0.1), SceneTreeTimer.SignalName.Timeout);
        }
        foreach (var key in new[] { Key.Escape, Key.Escape, Key.J })
        {
            if (key == Key.J)
                await Point(new(110, -40), true);
            foreach (bool pressed in new[] { true, false })
                Input.ParseInputEvent(new InputEventKey { Keycode = key, PhysicalKeycode = key, Pressed = pressed });
        }
        await Point(new(-20, -40), false);
        await Shoot($"{folders[0]}/station_destination.png");
        await Point(new(-20, -40), true);
        for (int i = 0; i < 90; i++)
            fleet.Advance(0.1f);
        var film = main.GetNode<FilmView>("Film");
        film.Start(arriving);
        film.Show(FilmShot.Cab);
        await Shoot($"{folders[0]}/station_arriving.png");
        film.Stop();
        for (int i = 0; i < 600; i++)
            fleet.Advance(0.1f);
        rig.JumpTo(new Vector3(-20, 0, -40));
        await Shoot($"{folders[0]}/station_arrived.png");
        GD.Print($"train: {arriving.Notice}");

        var clock = System.Diagnostics.Stopwatch.StartNew();
        var measured = PlatformPlanner.Plan(_network, new(-110, -60), new(0, -1), new(150, -65), new(StationStyle.Modern, true, 6f));
        GD.Print($"planning {measured.Platform!.Length:0} m: {clock.Elapsed.TotalMilliseconds:0.0} ms");
        clock.Restart();
        _network.Add(measured.Platform!);
        GD.Print($"building it: {clock.Elapsed.TotalMilliseconds:0.0} ms");
        _network.Undo();
        await Shoot($"{folders[0]}/station_far.png");
        GD.Print($"draw calls: {RenderingServer.GetRenderingInfo(RenderingServer.RenderingInfo.TotalDrawCallsInFrame)}");

        var camera = new Camera3D { Fov = 60f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        main.GetNode<DirectionalLight3D>("Sun").ShadowEnabled = true;
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("modern", new(-112, 3.0f, -55.5f), new(-80, 3.4f, -54.0f)), ("open", new(-90, 2.9f, -45.8f), new(-40, 1.5f, -45)),
            ("under", new(-85, 2.8f, -53.5f), new(-50, 2.6f, -56)), ("crossing", new(-70, 4.0f, -31), new(-58, 0.8f, -46)),
            ("side", new(10, 4.5f, -22), new(-10, 2, -40)), ("ends", new(-128, 3.5f, -34), new(-116, 1f, -46)),
            ("old", new(-30, 2.4f, 2.2f), new(20, 0.6f, 3.6f)), ("old_crossing", new(-29, 3.0f, -4), new(-17, 0.4f, 3)),
            ("old_ends", new(-97, 3f, 14), new(-86, 1f, 3)), ("bend", new(-26, 4, 47), new(20, 2, 60)),
            ("signal", new(52, 3f, -44), new(62, 3f, -47.5f)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot($"{folders[0]}/station_{name}.png");
        }
        GetTree().Quit();
    }

    private void Platform(Vector2 from, Vector2 to, float side, PlatformWish wish)
    {
        var plan = PlatformPlanner.Plan(_network, from, new Vector2(0, side), to, wish);
        if (plan.IsValid)
            _network.Add(plan.Platform!);
        else
            GD.PushError($"Platform {from}: {plan.Problem}");
    }

    private void Crosswalk(Vector2 from, Vector2 to, StationStyle style)
    {
        var plan = CrosswalkPlanner.Plan(_network, from, 0f, to, style);
        if (plan.IsValid)
            _network.Add(plan.Crosswalk);
        else
            GD.PushError($"Crosswalk {from}: {plan.Problem}");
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

    private async System.Threading.Tasks.Task Shoot(string path)
    {
        await ToSignal(GetTree().CreateTimer(0.5), SceneTreeTimer.SignalName.Timeout);
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        GetViewport().GetTexture().GetImage().SavePng(path);
    }
}
