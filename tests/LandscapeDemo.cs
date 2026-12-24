using System.Linq;
using Godot;
using Slopsim.Map;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>A station with its buildings among trees, and a tunnel, for looking at. Saves pictures into the folder given after "--".</summary>
public partial class LandscapeDemo : Node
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
        var wired = new TrackEquipment(Catenary.Dc3kV);
        foreach (float z in new[] { -50f, -40f, -30f })
            Lay(new(-300, z), new(300, z), wired);
        // Comes nearer to the outer track, with a platform between them all the same.
        Build(new TrackCurve(new Vector2(-60, -20), 0f, 60, 0f), wired);
        Build(TrackCurve.Tangent(new Vector2(0, -20), 0f, new Vector2(120, -21.5f))!.Value, wired);

        Platform(new(-90, -50), new(90, -53), -1, new(StationStyle.Modern, true, null));
        Platform(new(-90, -50), new(90, -43), 1, new(StationStyle.Modern, true, 3f));
        Platform(new(-50, -30), new(90, -25), 1, new(StationStyle.Modern, false, 3f));
        Building(new(0, -70), BuildingKind.Town);
        Building(new(75, -70), BuildingKind.Modern);
        Building(new(-75, -70), BuildingKind.Country);
        Building(new(130, -65), BuildingKind.SignalBox);

        Lay(new(-200, 60), new(200, 60), new TrackEquipment(Sleepers: Sleepers.Wood));
        Platform(new(-40, 60), new(40, 57), -1, new(StationStyle.Old, false, null));
        Building(new(0, 45), BuildingKind.Country);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        string folder = folders[0];
        var fleet = main.GetNode<FleetView>("Trains").Fleet;
        fleet.Place(_network.Find(new Vector2(0, -40), 1f)!.Value, true, [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee]);
        fleet.Place(_network.Find(new Vector2(-20, -20), 1f)!.Value, true, [VehicleType.EsoRegioJet]);
        var rig = main.GetNode<CameraRig>("CameraRig");
        var panel = main.GetNode<TrackPanel>("TrackPanel");
        rig.JumpTo(new Vector3(20, 0, -45), 120f);
        await Shoot($"{folder}/land_station.png");
        rig.JumpTo(new Vector3(-10, 0, -60), 45f);
        await Shoot($"{folder}/land_town.png");
        rig.JumpTo(new Vector3(0, 0, 50), 60f);
        await Shoot($"{folder}/land_country.png");
        rig.JumpTo(Vector3.Zero, 1000f);
        await Shoot($"{folder}/land_far.png");
        // To either side of where trees get simpler.
        rig.JumpTo(new Vector3(300, 0, 300), 325f);
        await Shoot($"{folder}/land_woods.png");
        rig.JumpTo(new Vector3(300, 0, 300), 335f);
        await Shoot($"{folder}/land_woods_simple.png");
        var tunnels = main.GetNode<TunnelView>("Tunnels").Tunnels;
        rig.JumpTo(TrackMesher.ToWorld(tunnels[0].Portal), 60f);
        await Shoot($"{folder}/land_tunnel0.png");
        rig.JumpTo(TrackMesher.ToWorld(tunnels[1].Portal), 60f);
        await Shoot($"{folder}/land_tunnel1.png");
        // What the windows look like.
        rig.JumpTo(new Vector3(20, 0, -45), 90f);
        panel.OpenSaves([("Hlavní trať", System.DateTime.Now), ("Hra 1", System.DateTime.Now.AddDays(-3))], "Hlavní trať");
        var station = _network.Stations.Values.First();
        main.GetNode<TrackTool>("TrackTool").ProcessMode = ProcessModeEnum.Disabled;
        panel.Info.ShowStation(station, "Nástupiště 2", "180 m, šířka 6,7 m. Ve stanici nástupišť: 3, budov: 4");
        await Shoot($"{folder}/land_windows.png");
        panel.Info.Clear();
        panel.CloseSaves();
        panel.ShowMode(TrackMode.Building);
        await Shoot($"{folder}/land_tool.png");

        // Planting and felling.
        var tool = main.GetNode<TrackTool>("TrackTool");
        tool.ProcessMode = ProcessModeEnum.Inherit;
        rig.JumpTo(new Vector3(120, 0, -90), 110f);
        await Tap(Key.Y);
        await Press(main, "PlantReach2");
        await Point(new Vector2(110, -100));
        await Shoot($"{folder}/land_planting.png");
        await Press(main, "PlantReach0");
        await Press(main, "PlantKind2");
        await Point(new Vector2(118, -80));
        await Shoot($"{folder}/land_planting_one.png");
        await Tap(Key.X);
        await Press(main, "PlantReach2");
        await Point(new Vector2(150, -130));
        await Shoot($"{folder}/land_felling.png");
        await Tap(Key.Escape);

        // From near, as in a film.
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        var near = new Camera3D { Fov = 50f, Far = 5000f, Environment = FilmView.CreateDaylight() };
        AddChild(near);
        near.MakeCurrent();
        async System.Threading.Tasks.Task Look(string name, Vector3 from, Vector3 at)
        {
            near.LookAtFromPosition(from, at);
            await Shoot($"{folder}/land_{name}.png");
        }
        await Look("near_town", new(30, 9, -30), new(0, 5, -70));
        await Look("near_modern", new(105, 8, -36), new(72, 4, -66));
        await Look("near_platform", new(28, 4.5f, -47.5f), new(-10, 2.2f, -46));
        await Look("near_uneven", new(75, 7, -14), new(20, 0, -26));
        await Look("near_country", new(18, 5, 66), new(-2, 3, 46));
        await Look("near_box", new(118, 6, -48), new(132, 4, -62));
        await Look("near_trees", new(200, 14, 120), new(320, 0, 260));
        foreach (var (tunnel, i) in tunnels.Select((t, i) => (t, i)))
        {
            var ahead = TrackCurve.Direction(tunnel.Heading);
            var from = tunnel.Portal + ahead * 32f + TrackCurve.RightOf(tunnel.Heading) * (i == 0 ? 14f : -3f);
            await Look($"near_tunnel{i}", TrackMesher.ToWorld(from, i == 0 ? 9f : 3.5f), TrackMesher.ToWorld(tunnel.Portal, 5f));
        }
        GetTree().Quit();
    }

    private void Lay(Vector2 from, Vector2 to, TrackEquipment equipment)
    {
        var (start, end) = (_network.AnchorAt(from, 1f), _network.AnchorAt(to, 1f));
        _network.Build(start, end, TrackPlanner.Plan(_network, start, end).Curves, equipment);
    }

    private void Build(TrackCurve curve, TrackEquipment equipment) =>
        _network.Build(_network.AnchorAt(curve.Start, 1f), TrackAnchor.Free(curve.End), [curve], equipment);

    private void Platform(Vector2 from, Vector2 to, float side, PlatformWish wish)
    {
        var plan = PlatformPlanner.Plan(_network, from, new Vector2(0, side), to, wish);
        if (!plan.IsValid)
            throw new System.InvalidOperationException($"Platform at {from}: {plan.Problem}");
        _network.Add(plan.Platform!);
    }

    private void Building(Vector2 place, BuildingKind kind)
    {
        var plan = BuildingPlanner.Plan(_network, place, kind, 0);
        if (!plan.IsValid)
            throw new System.InvalidOperationException($"{kind} at {place}: {plan.Problem}");
        _network.Add(plan.Building);
    }

    private async System.Threading.Tasks.Task Tap(Key key)
    {
        using var press = new InputEventKey { Keycode = key, PhysicalKeycode = key, Pressed = true };
        GetViewport().PushInput(press);
        await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    private async System.Threading.Tasks.Task Press(Node main, string button)
    {
        ((Button)main.FindChild(button, true, false)).EmitSignal(BaseButton.SignalName.Pressed);
        await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    private async System.Threading.Tasks.Task Point(Vector2 ground)
    {
        await ToSignal(GetTree().CreateTimer(0.6), SceneTreeTimer.SignalName.Timeout);
        var at = GetViewport().GetCamera3D().UnprojectPosition(TrackMesher.ToWorld(ground));
        using var move = new InputEventMouseMotion { Position = at, GlobalPosition = at };
        GetViewport().PushInput(move);
    }

    private async System.Threading.Tasks.Task Shoot(string file)
    {
        await ToSignal(GetTree().CreateTimer(0.5), SceneTreeTimer.SignalName.Timeout);
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        GetViewport().GetTexture().GetImage().SavePng(file);
    }
}
