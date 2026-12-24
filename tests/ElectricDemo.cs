using System;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// A neutral section between 3 kV and 25 kV with its signs, and a train that is called onto taken
/// track. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/ElectricDemo.tscn -- /some/folder
/// </summary>
public partial class ElectricDemo : Node
{
    private TrackNetwork _network = null!;
    private Camera3D _camera = null!;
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
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;
        _folder = OS.GetCmdlineUserArgs().FirstOrDefault();
        var fleet = main.GetNode<FleetView>("Trains").Fleet;

        // Two tracks with masts of their own, and three that share gantries.
        foreach (float z in new[] { 0f, 5f, 60f, 65f, 70f })
        {
            Lay(new(-1000, z), new(-50, z), Catenary.Dc3kV);
            Lay(new(-50, z), new(50, z), Catenary.Neutral);
            Lay(new(50, z), new(1000, z), Catenary.Ac25kV);
        }
        // Sidings without a wire on either side, and one track where it ends.
        Lay(new(-300, 5), new(-150, 30), Catenary.None);
        Lay(new(-300, 0), new(-150, -25), Catenary.None);
        Lay(new(-150, -25), new(0, -25), Catenary.Dc3kV);
        var train = fleet.Place(At(-260, 0), true, [VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee]);
        fleet.Send(train, Destination.OnTrack(_network, At(700, 0)));

        // A track taken by coaches, with an entry signal before it.
        Lay(new(-400, 130), new(300, 130), Catenary.None);
        var entry = _network.PlaceSignal(_network.AnchorAt(new Vector2(-60, 130), 1f), 0f, SignalType.Entry);
        fleet.Place(At(80, 130), true, [VehicleType.Bpee, VehicleType.Bpee]);
        var called = fleet.Place(At(-110, 130), true, [VehicleType.BrejlovecCeskeDrahy]);
        fleet.Send(called, Destination.Joint(_network.AnchorAt(new Vector2(300, 130), 1f).NodeId!.Value));

        var rig = main.GetNode<CameraRig>("CameraRig");
        rig.JumpTo(new Vector3(-45, 0, 0));
        rig.ZoomBy(-7);
        await Shoot("rig");
        rig.JumpTo(new Vector3(-60, 0, 130));
        var click = GetViewport().GetCamera3D().UnprojectPosition(TrackMesher.ToWorld(fleet.StancesOf(called)[0].Middle));
        await Until(() => fleet.MayCallOn(called));
        for (int i = 0; i < 2; i++)
        {
            Input.ParseInputEvent(new InputEventMouseMotion { Position = click, GlobalPosition = click });
            await ToSignal(GetTree().CreateTimer(0.1), SceneTreeTimer.SignalName.Timeout);
            click = GetViewport().GetCamera3D().UnprojectPosition(TrackMesher.ToWorld(fleet.StancesOf(called)[0].Middle));
        }
        Input.ParseInputEvent(new InputEventMouseButton { Position = click, GlobalPosition = click, ButtonIndex = MouseButton.Left, Pressed = true });
        Input.ParseInputEvent(new InputEventMouseButton { Position = click, GlobalPosition = click, ButtonIndex = MouseButton.Left });
        await Shoot("waiting");
        if (main.FindChild("CallOnTrain", true, false) is not Button { Text: not "" } button || !button.IsVisibleInTree())
            throw new InvalidOperationException("The train cannot be called on.");
        button.EmitSignal(BaseButton.SignalName.Pressed);
        var signals = main.GetNode<SignalView>("Signals");
        await Until(() => signals.Interlocking.IsCallingOn(entry));
        await Shoot("called");
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        _camera = new Camera3D { Fov = 50f, Environment = FilmView.CreateDaylight() };
        AddChild(_camera);
        _camera.MakeCurrent();
        await Look("call_on", new(-66, 4, 134), new(-60, 4.2f, 132));
        await Look("lower", new(-59, 5.2f, 1), new(-51, 6.6f, 0));
        await Look("raise", new(41, 5.2f, 1), new(49, 6.6f, 0));
        await Look("cab", new(20, 2.9f, 0), new(49, 5, 0));
        await Look("gantry", new(33, 5, 65), new(49, 7f, 65));
        await Look("side", new(-50, 6.2f, 7), new(-50, 6.6f, 0));
        Vector3 Of(ElectricSignKind kind) => signals.ElectricSigns.PlaceOf(signals.ElectricSigns.Signs.First(s => s.Kind == kind && Mathf.Cos(s.Heading) > 0f));
        await Look("switch", Of(ElectricSignKind.NoWireRight) + new Vector3(-9, -1.5f, 1), Of(ElectricSignKind.NoWireRight));
        await Look("prepare", Of(ElectricSignKind.PrepareToLower) + new Vector3(-9, -1.5f, 1), Of(ElectricSignKind.PrepareToLower));
        await Look("wire_end", new(-165, 3, -22), new(-150, 6, -25));

        await Until(() => TripTests.Nose(fleet, train).X > 0f);
        await Look("coasting", new(10, 5, -14), new(-6, 3, 0));
        await Until(() => TripTests.Nose(fleet, train).X > 90f);
        await Look("fed_again", new(100, 5, -14), new(78, 3, 0));
        GetTree().Quit(_folder == null ? 1 : 0);
    }

    private TrackPosition At(float x, float z) => _network.Find(new Vector2(x, z), 1f)!.Value;

    private void Lay(Vector2 from, Vector2 to, Catenary wire)
    {
        var (start, end) = (_network.AnchorAt(from, 1f), _network.AnchorAt(to, 1f));
        var plan = TrackPlanner.Plan(_network, start, end);
        if ((plan.Problem ?? Electrification.FindProblem(_network, [new TrackJob(start, end, plan.Curves)], wire)) is { } problem)
            throw new InvalidOperationException($"{from} to {to}: {problem}");
        _network.Build(start, end, plan.Curves, new TrackEquipment(wire));
    }

    private async Task Look(string name, Vector3 from, Vector3 to)
    {
        _camera.LookAtFromPosition(from, to);
        await Shoot(name);
    }

    private async Task Until(Func<bool> condition)
    {
        for (int i = 0; i < 60 * 40 && !condition(); i++)
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    private async Task Shoot(string name)
    {
        await ToSignal(GetTree().CreateTimer(0.3), SceneTreeTimer.SignalName.Timeout);
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        if (_folder != null)
            GetViewport().GetTexture().GetImage().SavePng($"{_folder}/electric_{name}.png");
    }
}
