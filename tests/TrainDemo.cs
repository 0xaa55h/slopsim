using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Locomotives and coaches to look at. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/TrainDemo.tscn -- /some/folder
/// </summary>
public partial class TrainDemo : Node
{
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
        var network = main.GetNode<TrackView>("Tracks").Network;
        var fleet = main.GetNode<FleetView>("Trains").Fleet;

        var wired = new TrackEquipment(Catenary.Dc3kV);
        void Lay(Vector2 from, float curvature, TrackEquipment equipment)
        {
            var curve = new TrackCurve(from, 0f, 160f, curvature);
            network.Build(TrackAnchor.Free(curve.Start), TrackAnchor.Free(curve.End), [curve], equipment);
        }
        Lay(new(-80, 0), 0f, wired);
        Lay(new(-80, 6), 0f, default);
        Lay(new(-80, 30), 1 / 190f, wired);
        Lay(new(-80, -40), 0f, wired);
        Lay(new(-80, -70), -1 / 190f, wired);
        void Place(float x, float z, bool forward, VehicleType type) =>
            fleet.Place(network.Find(new Vector2(x, z), 3f)!.Value, forward, [type]);
        Place(0, 0, true, VehicleType.EsoOriginal);
        Place(-2, 6, true, VehicleType.EsoCeskeDrahy);
        Place(-20, 0, false, VehicleType.EsoCeskeDrahy);
        Place(-55, 31.5f, true, VehicleType.EsoOriginal);
        Place(22, 6, true, VehicleType.EsoRegioJet);
        Place(22, 0, false, VehicleType.EsoRegioJet);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        var rig = main.GetNode<CameraRig>("CameraRig");
        await Shoot($"{folders[0]}/loco_default.png");
        rig.ZoomBy(-100);
        rig.JumpTo(new Vector3(-52, 0, 34));
        await Shoot($"{folders[0]}/loco_curve.png");
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        var camera = new Camera3D { Fov = 35f };
        AddChild(camera);
        camera.MakeCurrent();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("front", new(16, 4.5f, 16), new(2, 2.4f, 4)), ("side", new(-2, 3.2f, 32), new(-2, 2.6f, 6)),
            ("blue", new(17, 6f, -14), new(1.5f, 2.6f, 0)), ("regiojet", new(38, 5f, 20), new(24, 2.4f, 5)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot($"{folders[0]}/loco_{name}.png");
        }
        // Class 754 in both liveries, on track without a wire.
        Lay(new(-80, 60), 0f, default);
        Place(0, 60, true, VehicleType.BrejlovecCeskeDrahy);
        Place(25, 60, true, VehicleType.BrejlovecWhiteCabs);
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("front", new(16.5f, 2.6f, 64.5f), new(2, 2.3f, 60)), ("rear", new(-15f, 3f, 65), new(-2, 2.3f, 60)),
            ("white", new(43, 3.4f, 66), new(26, 2.4f, 60)), ("above", new(12, 10f, 70), new(0, 2.6f, 60)),
            ("bogie", new(6, 1.6f, 66), new(4.5f, 1.6f, 60)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot($"{folders[0]}/754_{name}.png");
        }
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        camera.Size = 17f * GetViewport().GetVisibleRect().Size.Y / GetViewport().GetVisibleRect().Size.X;
        foreach (var (name, x, side) in new[] { ("right", 0f, 1f), ("left", 0f, -1f), ("white_right", 25f, 1f), ("white_left", 25f, -1f) })
        {
            camera.LookAtFromPosition(new Vector3(x, 2.4f, 60 + side * 12f), new Vector3(x, 2.4f, 60));
            await Shoot($"{folders[0]}/754_{name}.png");
        }
        camera.Projection = Camera3D.ProjectionType.Perspective;
        // Class 163 in both liveries under 3 kV, and one that finds the wrong wire.
        Lay(new(-80, 90), 0f, wired);
        Place(0, 90, true, VehicleType.PershingGreen);
        Place(25, 90, true, VehicleType.PershingCeskeDrahy);
        Lay(new(-80, 110), 0f, new TrackEquipment(Catenary.Ac25kV));
        Place(0, 110, true, VehicleType.PershingGreen);
        Place(25, 110, true, VehicleType.EsoOriginal);
        camera.Environment = FilmView.CreateDaylight();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("front", new(17f, 3.2f, 97), new(2, 2.4f, 90)), ("left", new(-16f, 3.4f, 81), new(-1, 2.4f, 90)),
            ("cd", new(43, 3.4f, 97), new(26, 2.4f, 90)), ("wrong_wire", new(48, 8f, 126), new(14, 3f, 110)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot($"{folders[0]}/163_{name}.png");
        }
        fleet.Place(network.Find(new Vector2(5, -40), 3f)!.Value, true,
            [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee, VehicleType.Bpee]);
        fleet.Place(network.Find(new Vector2(-40, -74.2f), 3f)!.Value, true, [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee]);
        // The train is 90.3 m long with its middle at 5 m, so its last coach ends at -40 m.
        camera.Environment = FilmView.CreateDaylight();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("end", new(-45.5f, 2.2f, -35.2f), new(-38, 2.5f, -40)), ("door", new(-34.5f, 2.6f, -45f), new(-37.5f, 2.2f, -40)),
            ("joint", new(-14f, 3.2f, -32), new(-16, 2.3f, -40)), ("train", new(62, 7f, -20), new(28, 1.5f, -40)),
            ("bogie", new(-33f, 1.6f, -34), new(-36, 1.4f, -40)), ("above", new(-60, 16f, -22), new(-20, 1.5f, -42)),
            ("bend", new(-20, 14f, -50), new(-45, 1.5f, -74)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot($"{folders[0]}/coach_{name}.png");
        }
        // The whole second coach straight from both sides, like the reference photo.
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        camera.Size = 25.5f * GetViewport().GetVisibleRect().Size.Y / GetViewport().GetVisibleRect().Size.X;
        foreach (var (name, side) in new[] { ("right", 1f), ("left", -1f) })
        {
            camera.LookAtFromPosition(new Vector3(-3.4f, 2.6f, -40 + side * 9f), new Vector3(-3.4f, 2.6f, -40));
            await Shoot($"{folders[0]}/coach_{name}.png");
        }
        // Straight from the left like the reference photo, 131.7 pixels to the metre at 2160 wide.
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        camera.Size = 16.4f * GetViewport().GetVisibleRect().Size.Y / GetViewport().GetVisibleRect().Size.X;
        camera.LookAtFromPosition(new Vector3(22, 3.1f, 60), new Vector3(22, 3.1f, 0));
        foreach (var train in new System.Collections.Generic.List<Train>(fleet.Trains.Values))
            if (train.Vehicles[0] != VehicleType.EsoRegioJet || !train.Way[0].Travel.Forward)
                fleet.Remove(train.Id);
        await Shoot($"{folders[0]}/loco_right.png");
        camera.LookAtFromPosition(new Vector3(22, 3.1f, -60), new Vector3(22, 3.1f, 0));
        await Shoot($"{folders[0]}/loco_left.png");
        GetTree().Quit();
    }

    private async System.Threading.Tasks.Task Shoot(string path)
    {
        await ToSignal(GetTree().CreateTimer(0.7), SceneTreeTimer.SignalName.Timeout);
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        GetViewport().GetTexture().GetImage().SavePng(path);
    }
}
