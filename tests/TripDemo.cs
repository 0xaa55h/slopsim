using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// The interface and a train on its way, to look at. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/TripDemo.tscn -- /some/folder
/// </summary>
public partial class TripDemo : Node
{
    private const float East = 0f;

    private TrackNetwork _network = null!;
    private Camera3D _camera = null!;

    public override async void _Ready()
    {
        try
        {
            await Show();
        }
        catch (System.Exception e)
        {
            GD.PushError(e.ToString());
            GetTree().Quit(1);
        }
    }

    private async Task Show()
    {
        // Screenshots wait for frames that would otherwise not be drawn.
        OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;
        var fleet = main.GetNode<FleetView>("Trains").Fleet;
        Lay(new(-700, 0), new(900, 0));
        Lay(new(-140, 0), new(-60, 15));
        Lay(new(260, 0), new(180, 15));
        Lay(new(-60, 15), new(180, 15));
        Place(-160, 0, SignalType.Entry);
        Place(20, 0, SignalType.Exit);
        Place(60, 37, SignalType.Exit, 15f);
        Place(330, 0, SignalType.Block);
        Place(700, 0, SignalType.Entry);
        fleet.Place(_network.Find(new Vector2(-20, 0), 1f)!.Value, true, [VehicleType.EsoRegioJet]);
        fleet.Place(_network.Find(new Vector2(-230, 0), 1f)!.Value, true, [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee]);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        var rig = main.GetNode<CameraRig>("CameraRig");
        _camera = rig.GetNode<Camera3D>("Camera");
        async Task Shoot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.5), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folders[0]}/trip_{name}.png");
        }

        await Shoot("idle");
        Tap(Key.T);
        await Shoot("laying");
        Tap(Key.N);
        await Shoot("signals");
        Tap(Key.C);
        await Shoot("routes");
        Tap(Key.L);
        PointAt(new Vector2(45, 0));
        await Shoot("planner_empty");
        var panel = main.GetNode<TrackPanel>("TrackPanel");
        foreach (string add in new[] { "Vehicle362_cd", "Family1", "Vehiclebpee_cd", "Vehiclebpee_cd" })
        {
            ((BaseButton)panel.FindChild(add, true, false)).EmitSignal(BaseButton.SignalName.Pressed);
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
        }
        await Shoot("planner");
        Tap(Key.Escape);
        await Click(new Vector2(20, 2.5f));
        await Shoot("signal");
        rig.JumpTo(new Vector3(-190, 0, 0));
        await Shoot("elsewhere");
        await Click(new Vector2(-230, 0));
        Tap(Key.J);
        rig.ZoomBy(8);
        rig.JumpTo(new Vector3(60, 0, 0));
        await ToSignal(GetTree().CreateTimer(0.8), SceneTreeTimer.SignalName.Timeout);
        PointAt(new Vector2(330, 2.5f));
        await Shoot("destination");
        await Click(new Vector2(330, 2.5f));
        await Shoot("sent");
        for (int i = 0; i < 26 * 10; i++)
            fleet.Advance(0.1f);
        rig.ZoomBy(-9);
        rig.JumpTo(new Vector3(-60, 0, 14));
        await Shoot("under_way");
        var watched = main.GetNode<TrackTool>("TrackTool").SelectedTrain!;
        using (var press = new InputEventKey { Keycode = Key.N, Pressed = true })
            GetViewport().PushInput(press);
        await Shoot("signal_tool");
        using (var press = new InputEventKey { Keycode = Key.Escape, Pressed = true })
            GetViewport().PushInput(press);
        var film = main.GetNode<FilmView>("Film");
        film.Start(watched);
        foreach (var shot in System.Enum.GetValues<FilmShot>())
        {
            film.Show(shot);
            await Shoot($"film_{shot}");
        }
        // Pushed by its locomotive, so that a coach leads.
        fleet.Place(_network.Find(new Vector2(560, 0), 1f)!.Value, true, [VehicleType.Bpee, VehicleType.EsoCeskeDrahy]);
        film.Start(fleet.Trains.Values.Last());
        foreach (var shot in new[] { FilmShot.Cab, FilmShot.Side })
        {
            film.Show(shot);
            await Shoot($"pushed_{shot}");
        }
        // Going back, so that its last vehicle, the locomotive, leads with its rear end.
        fleet.Send(fleet.Trains.Values.Last(), Destination.OnTrack(_network, _network.Find(new Vector2(450, 0), 1f)!.Value));
        for (int i = 0; i < 60; i++)
            fleet.Advance(0.1f);
        film.Show(FilmShot.Cab);
        await Shoot("reversed_Cab");
        var diesel = fleet.Place(_network.Find(new Vector2(650, 0), 1f)!.Value, true, [VehicleType.BrejlovecCeskeDrahy, VehicleType.Bpee]);
        film.Start(diesel);
        foreach (var shot in new[] { FilmShot.Cab, FilmShot.Chase })
        {
            film.Show(shot);
            await Shoot($"diesel_{shot}");
        }
        film.Stop();
        rig.JumpTo(new Vector3(60, 0, 0));
        await ToSignal(GetTree().CreateTimer(0.8), SceneTreeTimer.SignalName.Timeout);
        Tap(Key.X);
        var (line, mast) = main.GetNode<TrackView>("Tracks").Overheads.Values.SelectMany(l => l.Supports.Select(s => (l, s)))
            .MinBy(m => m.l.Segment.Curve.PointAt(m.s.Along).DistanceTo(new Vector2(60, 0)));
        PointAt(line.Segment.Curve.PointAt(mast.Along) + TrackCurve.RightOf(line.Segment.Curve.HeadingAt(mast.Along)) * mast.Feet[0]);
        await Shoot("remove_mast");
        GetTree().Quit();
    }

    private Vector2 OnScreen(Vector2 ground) => GetViewport().GetFinalTransform() * _camera.UnprojectPosition(TrackMesher.ToWorld(ground));

    private void PointAt(Vector2 ground)
    {
        var at = OnScreen(ground);
        Send(new InputEventMouseMotion { Position = at, GlobalPosition = at });
    }

    private async Task Click(Vector2 ground)
    {
        PointAt(ground);
        var at = OnScreen(ground);
        foreach (bool pressed in new[] { true, false })
        {
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
            Send(new InputEventMouseButton { Position = at, GlobalPosition = at, ButtonIndex = MouseButton.Left, Pressed = pressed });
        }
        await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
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

    private void Lay(Vector2 from, Vector2 to)
    {
        var start = _network.AnchorAt(from, 1f);
        var end = _network.AnchorAt(to, 1f);
        _network.Build(start, end, TrackPlanner.Plan(_network, start, end).Curves, new TrackEquipment(Catenary.Dc3kV));
    }

    private TrackSignal Place(float x, float z, SignalType type, float range = 1f) =>
        _network.PlaceSignal(_network.AnchorAt(new Vector2(x, z), range), East, type);
}
