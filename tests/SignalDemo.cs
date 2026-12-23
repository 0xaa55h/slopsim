using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>
/// Builds a small station with signals and routes to look at. Saves screenshots and quits if
/// given a folder: godot-mono --path . res://tests/SignalDemo.tscn -- /some/folder
/// </summary>
public partial class SignalDemo : Node
{
    private const float East = 0f;
    private const float West = Mathf.Pi;

    private TrackNetwork _network = null!;

    public override async void _Ready()
    {
        try
        {
            await Build();
        }
        catch (System.Exception e)
        {
            GD.PushError(e.ToString());
            GetTree().Quit(1);
        }
    }

    private async System.Threading.Tasks.Task Build()
    {
        // Screenshots wait for frames that would otherwise not be drawn.
        OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;
        var control = main.GetNode<SignalView>("Signals").Interlocking;

        Lay(new(-700, 0), new(900, 0));
        Lay(new(-140, 0), new(-60, 15));
        Lay(new(260, 0), new(180, 15));
        Lay(new(-60, 15), new(180, 15));

        Place(-500, 0, East, SignalType.Distant);
        var entry = Place(-160, 0, East, SignalType.Entry);
        var exitMain = Place(20, 0, East, SignalType.Exit);
        Place(20, 0, West, SignalType.Exit);
        var exitLoop = Place(60, 37, East, SignalType.Exit, 15f);
        Place(-20, 0, East, SignalType.Repeater);
        Place(-150, 0, West, SignalType.Shunting);
        var block = Place(330, 0, East, SignalType.Block);
        Place(350, 0, East, SignalType.EtcsBlock);
        Place(360, 0, East, SignalType.EtcsLocation);
        Place(370, 0, East, SignalType.EtcsStop);

        Place(-300, 0, East, SignalType.SpeedBoard, speed: 100);
        Place(-320, 0, East, SignalType.SpeedWarning, speed: 100);
        control.SetRoute(entry.Id, exitLoop.NodeId);
        control.SetRoute(exitMain.Id, block.NodeId);
        AddGallery(main.GetNode<SignalView>("Signals"));

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        var rig = main.GetNode<CameraRig>("CameraRig");
        await Shoot($"{folders[0]}/signals_station.png");
        rig.ZoomBy(-9);
        rig.JumpTo(new Vector3(-160, 0, 0));
        await Shoot($"{folders[0]}/signals_back.png");
        rig.RotateQuarter(2);
        await Shoot($"{folders[0]}/signals_front.png");
        rig.JumpTo(new Vector3(-310, 0, 0));
        await Shoot($"{folders[0]}/signals_boards.png");
        rig.RotateQuarter(-2);
        rig.JumpTo(GalleryCentre);
        await Shoot($"{folders[0]}/signals_gallery.png");

        AddTypes(main.GetNode<SignalView>("Signals"));
        var camera = new Camera3D { Fov = 40f };
        AddChild(camera);
        camera.MakeCurrent();
        foreach (var (name, x, side) in new[] { ("lights", -7f, 6f), ("boards", 7f, 6f), ("rear", -7f, -6f) })
        {
            camera.LookAtFromPosition(TypesCentre + new Vector3(x + 4f, 5f, side * 2f), TypesCentre + new Vector3(x, 3f, 0f));
            await Shoot($"{folders[0]}/signals_close_{name}.png");
        }
        // From the side, as signals are mostly photographed.
        camera.LookAtFromPosition(TypesCentre + new Vector3(-20f, 3f, 5f), TypesCentre + new Vector3(-13.2f, 4.2f, 0f));
        await Shoot($"{folders[0]}/signals_close_side.png");
        // The back of an entry signal and what hangs from no mast of its own.
        camera.LookAtFromPosition(TypesCentre + new Vector3(-12.6f, 3f, -7f), TypesCentre + new Vector3(-12f, 3f, 0f));
        await Shoot($"{folders[0]}/signals_close_behind.png");
        camera.LookAtFromPosition(TypesCentre + new Vector3(-6f, 3f, 28f), TypesCentre + new Vector3(-6f, 3f, 20f));
        await Shoot($"{folders[0]}/signals_close_hung.png");
        GetTree().Quit();
    }

    private static readonly Vector3 TypesCentre = new(0, 0, 150);

    /// <summary>Every type side by side, to be seen from nearby.</summary>
    private void AddTypes(SignalView view)
    {
        var types = System.Enum.GetValues<SignalType>();
        for (int i = 0; i < types.Length; i++)
        {
            var model = new SignalModel(types[i], 200, view.Paint);
            AddChild(model);
            model.Position = TypesCentre + new Vector3((i - (types.Length - 1) / 2f) * 2.4f, 0, 0);
            model.Show(i % 2 == 0 ? SignalAspect.Stop with { Blue = Lamp.On } : SignalAspect.Expecting(false, 0).WithSpeed(60));
        }
        SignalType[] hung = [SignalType.Entry, SignalType.Exit, SignalType.Block, SignalType.EtcsStop];
        for (int i = 0; i < hung.Length; i++)
        {
            var model = new SignalModel(hung[i], 0, view.Paint, i < 3 ? SignalMount.Beam : SignalMount.Ground);
            AddChild(model);
            model.Position = TypesCentre + new Vector3(-9.6f + i * 2.4f, 0, 20);
            model.Show(hung[i] == SignalType.EtcsStop ? SignalAspect.ShuntingAllowed : SignalAspect.Expecting(true, 0).WithSpeed(40) with { White = Lamp.On });
        }
    }

    private static readonly Vector3 GalleryCentre = new(0, 0, -150);

    /// <summary>Every speed a main signal can show, side by side and facing the camera.</summary>
    private void AddGallery(SignalView view)
    {
        int[] speeds = [0, .. TrackSignal.LightSpeeds];
        for (int i = 0; i < speeds.Length; i++)
        {
            var model = new SignalModel(SignalType.Entry, 0, view.Paint) { Rotation = new Vector3(0, Mathf.Pi / 4, 0) };
            AddChild(model);
            model.Position = GalleryCentre + new Vector3(1, 0, -1) * (i - 2.5f) * 2.6f;
            model.Show(SignalAspect.Expecting(false, speeds[^(i + 1)]).WithSpeed(speeds[i]));
        }
    }

    private void Lay(Vector2 from, Vector2 to)
    {
        var start = _network.AnchorAt(from, 1f);
        var end = _network.AnchorAt(to, 1f);
        var plan = TrackPlanner.Plan(_network, start, end);
        if (plan.IsValid)
            _network.Build(start, end, plan.Curves, default);
        else
            GD.PushError($"{from} to {to}: {plan.Problem}");
    }

    private TrackSignal Place(float x, float z, float heading, SignalType type, float range = 1f, int speed = 0) =>
        _network.PlaceSignal(_network.AnchorAt(new Vector2(x, z), range), heading, type, speed);

    private async System.Threading.Tasks.Task Shoot(string path)
    {
        await ToSignal(GetTree().CreateTimer(0.7), SceneTreeTimer.SignalName.Timeout);
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        GetViewport().GetTexture().GetImage().SavePng(path);
    }
}
