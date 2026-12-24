using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Builds a sample station to look at. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/TrackDemo.tscn -- /some/folder
/// </summary>
public partial class TrackDemo : Node
{
    private TrackNetwork _network = null!;

    public override async void _Ready()
    {
        // Screenshots wait for frames that would otherwise not be drawn.
        OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;

        var dc = new TrackEquipment(Catenary.Dc3kV, Etcs: true);
        var ac = new TrackEquipment(Catenary.Ac25kV, Etcs: true, Bed: TrackBed.Slab);
        var old = new TrackEquipment(Sleepers: Sleepers.Wood);
        Lay(new(-200, 0), new(100, 0), dc);
        Lay(new(-200, 5), new(100, 5), ac);
        Lay(new(100, 0), new(300, 80), dc);
        Lay(new(100, 5), new(296, 83.5f), ac);
        Lay(new(-40, 0), new(40, 5), dc);
        Lay(new(-60, 0), new(20, -16), old);
        Lay(new(20, -16), new(120, -40), old);
        for (int i = 0; i < 4; i++)
            Lay(new(-200, 40 + i * 5), new(-60, 40 + i * 5), ac);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        var rig = main.GetNode<CameraRig>("CameraRig");
        await Shoot($"{folders[0]}/tracks_default.png");
        rig.ZoomBy(-9);
        await Shoot($"{folders[0]}/tracks_near.png");
        rig.ZoomBy(3);
        rig.JumpTo(new Vector3(-185, 0, 25));
        await Shoot($"{folders[0]}/tracks_ends.png");
        rig.JumpTo(Vector3.Zero);
        rig.ZoomBy(14);
        await Shoot($"{folders[0]}/tracks_far.png");

        _network.PlaceSignal(_network.AnchorAt(new Vector2(-105, 45), 1f), 0f, SignalType.Exit, 0, true);
        _network.PlaceSignal(_network.AnchorAt(new Vector2(-105, 50), 1f), 0f, SignalType.Entry, 0, true);
        _network.PlaceSignal(_network.AnchorAt(new Vector2(-105, 50), 1f), Mathf.Pi, SignalType.Block, 0, true);
        _network.PlaceSignal(_network.AnchorAt(new Vector2(-105, 55), 1f), 0f, SignalType.SpeedBoard, 120, true);
        _network.PlaceSignal(_network.AnchorAt(new Vector2(-150, 5), 1f), 0f, SignalType.Exit, 0, true);
        rig.ZoomBy(-14);
        rig.JumpTo(new Vector3(-105, 0, 48));
        rig.RotateQuarter(2);
        await Shoot($"{folders[0]}/tracks_gantry.png");
        var camera = new Camera3D { Fov = 50f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("close_end", new(-184, 3, 10), new(-199, 5, 3)), ("close_poles", new(-178, 2.5f, 12), new(-146, 5, 2)),
            ("close_gantry", new(-125, 3, 47.5f), new(-105, 6, 48.5f)), ("close_gantry_end", new(-180, 6, 34), new(-199, 5, 47)),
            ("close_pole_signal", new(-160, 4, 5), new(-150, 5, 6.5f)),
            ("close_bed_end", new(-203.5f, 1.8f, -3f), new(-199, 0.3f, 1.5f)), ("close_concrete", new(-190, 1.6f, -2.2f), new(-187, 0.4f, 0.4f)),
            ("close_wood", new(60, 2.2f, -23f), new(64, 0.4f, -27f)), ("close_switch", new(-52, 4f, -6f), new(-42, 0.3f, -1.5f)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot($"{folders[0]}/tracks_{name}.png");
        }
        GetTree().Quit();
    }

    private void Lay(Vector2 from, Vector2 to, TrackEquipment equipment)
    {
        var start = _network.AnchorAt(from, 1f);
        var end = _network.AnchorAt(to, 1f);
        var plan = TrackPlanner.Plan(_network, start, end);
        if (plan.IsValid)
            _network.Build(start, end, plan.Curves, equipment);
        else
            GD.PushError($"{from} to {to}: {plan.Problem}");
    }

    private async System.Threading.Tasks.Task Shoot(string path)
    {
        await ToSignal(GetTree().CreateTimer(0.6), SceneTreeTimer.SignalName.Timeout);
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        GetViewport().GetTexture().GetImage().SavePng(path);
    }
}
