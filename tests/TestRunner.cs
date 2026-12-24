using System;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Saves;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Run with: godot-mono --headless --path . res://tests/TestRunner.tscn
/// Exits 0 when everything passes, 1 otherwise. Add -- logic, -- trips or -- scene to run only
/// that part; the parts do not depend on each other and can run at the same time.
/// </summary>
public partial class TestRunner : Node
{
    private int _failures;

    public override async void _Ready()
    {
        try
        {
            var parts = OS.GetCmdlineUserArgs();
            bool Runs(string part) => parts.Length == 0 || parts.Contains(part);
            if (Runs("logic"))
            {
                TestTileGrid();
                TrackTests.Run(Check);
                ElectrificationTests.Run(Check);
                SignalTests.Run(Check);
                LayingTests.Run(Check);
                StationTests.Run(Check);
                TrainTests.Run(Check);
                VehicleModelTests.Run(Check);
                VegetationTests.Run(Check);
                VegetationTests.RunPlanting(Check);
            }
            if (Runs("trips"))
            {
                TripTests.Run(Check);
                SaveTests.Run(Check);
            }
            if (Runs("scene"))
            {
                // Whoever works on this computer meanwhile must not play along.
                GetWindow().MousePassthrough = true;
                GetWindow().Unfocusable = true;
                await TestMainScene();
            }
        }
        catch (Exception e)
        {
            Check(false, e.ToString());
        }
        GD.Print(_failures == 0 ? "ALL TESTS PASSED" : $"{_failures} FAILED");
        GetTree().Quit(_failures == 0 ? 0 : 1);
    }

    private void TestTileGrid()
    {
        Check(TileGrid.WorldToTile(Vector3.Zero) == new Vector2I(512, 512), "origin tile");
        Check(TileGrid.WorldToTile(new Vector3(-0.1f, 0, -0.1f)) == new Vector2I(511, 511), "negative coordinates floor");
        Check(TileGrid.TileToWorld(new Vector2I(512, 512)) == new Vector3(2, 0, 2), "tile centre");
        foreach (var tile in new Vector2I[] { new(0, 0), new(1023, 1023), new(3, 200) })
            Check(TileGrid.WorldToTile(TileGrid.TileToWorld(tile)) == tile, $"round trip {tile}");
        Check(TileGrid.IsInside(TileGrid.WorldToTile(new Vector3(-2048, 0, -2048))), "low edge is inside");
        Check(!TileGrid.IsInside(TileGrid.WorldToTile(new Vector3(2048, 0, 0))), "high edge is outside");
        Check(!TileGrid.IsInside(TileGrid.WorldToTile(new Vector3(-2048.1f, 0, 0))), "past low edge is outside");
        Check(TileGrid.SnapToTile(new Vector3(0.5f, 7, 3.9f)) == new Vector3(2, 7, 2), "snap keeps height");

        bool threw = false;
        try { new TileGrid().GetTile(new Vector2I(1024, 0)); }
        catch (ArgumentOutOfRangeException) { threw = true; }
        Check(threw, "reading outside the map throws");
    }

    private async Task TestMainScene()
    {
        // Tall, so that clicks pass between the game's windows and masts are not picked by mistake.
        GetWindow().Size = new Vector2I(1152, 1152);
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        var terrain = main.GetNode<Terrain>("Terrain");
        var rig = main.GetNode<CameraRig>("CameraRig");
        await Frames(2);

        Check(Enumerable.Range(0, TileGrid.Size * TileGrid.Size)
            .All(i => terrain.Grid.GetTile(new Vector2I(i % TileGrid.Size, i / TileGrid.Size)) == GroundType.Grass), "a new map is all grass");
        terrain.SetTile(new Vector2I(5, 6), GroundType.Rock);
        Check(terrain.Grid.GetTile(new Vector2I(5, 6)) == GroundType.Rock, "SetTile stores the type");

        Check(terrain.GetNode<MeshInstance3D>("Ground").Mesh is PlaneMesh { SubdivideWidth: > 40, SubdivideDepth: > 40 }, "the ground is made of small pieces");
        Check(!terrain.GridVisible, "grid starts hidden");
        await Tap(Key.G);
        Check(terrain.GridVisible, "G shows the grid");
        await Tap(Key.G);
        Check(!terrain.GridVisible, "G hides the grid again");

        await CheckKeyMovesScreen(rig, Key.W, Vector2.Up);
        await CheckKeyMovesScreen(rig, Key.D, Vector2.Right);
        await Tap(Key.E);
        await Frames(120);
        await CheckKeyMovesScreen(rig, Key.W, Vector2.Up);
        await CheckKeyMovesScreen(rig, Key.A, Vector2.Left);

        await Tap(Key.Q);
        await TestTrackTool(main, rig);

        for (int i = 0; i < 500; i++)
            rig.Pan(Vector2.Up, 0.1f);
        const float limit = TileGrid.HalfWorldSize;
        Check(Mathf.Abs(rig.TargetFocus.X) <= limit && Mathf.Abs(rig.TargetFocus.Z) <= limit, "pan stops at the edge");
        var edge = rig.TargetFocus;
        rig.Pan(Vector2.Down, 0.1f);
        Check(rig.TargetFocus != edge, "pan leaves the edge at once");

        for (int i = 0; i < 100; i++)
            rig.ZoomBy(1);
        Check(Mathf.IsEqualApprox(rig.TargetSize, CameraRig.MaxSize), "zoom out limit");
        for (int i = 0; i < 100; i++)
            rig.ZoomBy(-1);
        Check(Mathf.IsEqualApprox(rig.TargetSize, CameraRig.MinSize), "zoom in limit");
    }

    /// <summary>Uses the tool as a player would, through mouse and key events.</summary>
    private async Task TestTrackTool(Node main, CameraRig rig)
    {
        var network = main.GetNode<TrackView>("Tracks").Network;
        // The map's own tunnel tracks do not count.
        int Laid() => network.Segments.Values.Count(s => !s.Fixed);
        int Joints() => network.Segments.Values.Where(s => !s.Fixed).SelectMany(s => new[] { s.StartNode, s.EndNode }).Distinct().Count();
        Check(network.Segments.Count == 4 && Laid() == 0, "a new map has only its four tunnel tracks");
        var tool = main.GetNode<TrackTool>("TrackTool");
        var camera = rig.GetNode<Camera3D>("Camera");
        rig.ZoomBy(8);
        await Frames(150);
        var origin = new Vector2(rig.Position.X, rig.Position.Z);

        // It has moved to behind the platform.
        async Task ClickBuilding()
        {
            var place = network.Buildings.Values.Single().Place - origin;
            await Click(place.X, place.Y);
        }

        async Task TestStation(Node main, TrackNetwork network, TrackTool tool)
        {
            var info = main.GetNode<TrackPanel>("TrackPanel").Info;
            await Tap(Key.B);
            await Click(-35, 3);
            await Click(15, 3);
            await Tap(Key.I);
            await Press("BuildingKind3");
            await Click(-10, 9);
            Check(network.Buildings.Values.SingleOrDefault() is { Kind: BuildingKind.SignalBox } box
                && box.StationId == network.Platforms.Values.Single().StationId, "a click puts up a building of the station");
            await Tap(Key.Escape);
            await ClickBuilding();
            Check(tool.SelectedBuilding != null && info.Visible, "a click selects it");
            var entry = (LineEdit)main.FindChild("StationName", true, false);
            entry.GrabFocus();
            entry.Text = "Wsetín";
            var focus = main.GetNode<CameraRig>("CameraRig").TargetFocus;
            foreach (bool pressed in new[] { true, false })
            {
                Send(new InputEventKey { Keycode = Key.W, PhysicalKeycode = Key.W, Unicode = 'w', Pressed = pressed });
                await Frames(4);
            }
            Check(main.GetNode<CameraRig>("CameraRig").TargetFocus == focus && tool.Mode == TrackMode.Off, "writing its name does not move the map");
            entry.Text = "Vsetín";
            await Click(-10, 3);
            Check(network.Stations.Values.Single().Name == "Vsetín" && tool.SelectedPlatform != null && !entry.HasFocus(), "the new name holds once the map is clicked");
            Check(main.FindChildren("*", "", true, false).OfType<Label3D>().Count(l => l.Text == "Vsetín") >= 3, "it is on the signs and on the building");
            await Press("RemovePlace");
            Check(network.Platforms.Count == 0 && !info.Visible, "the window removes what is selected");
            await UndoKey();
            Check(network.Platforms.Count == 1, "which undoes");
        }

        async Task TestPlants(Node main, TrackNetwork network, TrackTool tool)
        {
            var plants = main.GetNode<VegetationView>("Vegetation");
            await Tap(Key.Y);
            await Press("PlantKind4");
            await Click(-30, -28);
            Check(network.Planted.SingleOrDefault() is { Kind: PlantKind.Bush }, "a click plants a bush");
            await Press("PlantKind1");
            await Press("PlantReach1");
            await Click(10, -32);
            int planted = network.Planted.Count;
            Check(planted > 4 && plants.Within(origin + new Vector2(10, -32), 10f).Count >= planted - 1, $"or a circle of trees ({planted})");
            await UndoKey();
            Check(network.Planted.Count == 1, "which undoes in one step");
            // Dragging, as with a brush.
            foreach (int x in new[] { -20, -10, 0, 10 })
            {
                var at = OnScreen(new Vector2(x, -36));
                if (x == -20)
                    Send(new InputEventMouseButton { Position = at, GlobalPosition = at, ButtonIndex = MouseButton.Left, Pressed = true });
                Send(new InputEventMouseMotion { Position = at, GlobalPosition = at, ButtonMask = MouseButtonMask.Left });
                await Frames(2);
                if (x == 10)
                    Send(new InputEventMouseButton { Position = at, GlobalPosition = at, ButtonIndex = MouseButton.Left, Pressed = false });
            }
            await Frames(2);
            int row = network.Planted.Count;
            Check(row > planted * 1.5f, $"dragging plants a row of them ({row})");

            await Tap(Key.X);
            await Press("PlantReach0");
            var tree = network.Planted.First(p => p.Kind == PlantKind.Spruce);
            // Where its middle is seen, which is not where it stands.
            await ClickAt(GetViewport().GetFinalTransform() * camera.UnprojectPosition(TrackMesher.ToWorld(tree.Place, tree.Size / 2f)), MouseButton.Left);
            Check(network.Planted.Count == row - 1, "remove fells the tree that is clicked");
            int segments = network.Segments.Count;
            await Press("PlantReach3");
            await Click(-5, -34);
            Check(network.Planted.Count < 3 && network.Segments.Count == segments, "or all in a circle, but no track");
            await UndoKey();
            Check(network.Planted.Count == row - 1, "which undoes");
            var game = Saves.SavedGame.Read(Saves.SavedGame.Of(1, null, main.GetNode<FleetView>("Trains").Fleet).Write());
            Check(game.Network.Planted!.ToHashSet().SetEquals(network.Planted), "they are saved");
            await UndoKey();
            await UndoKey();
            await UndoKey();
            Check(network.Planted.Count == 0, "all undone");
            await Press("PlantReach0");
            await Tap(Key.Escape);
        }

        async Task TestTime(Node main)
        {
            var trains = main.GetNode<FleetView>("Trains");
            bool Shows(int i) => ((Button)main.FindChild($"Time{i}", true, false)).ButtonPressed;
            Check(trains.TimeSpeed == 1 && Shows(1), $"time passes as it does ({trains.TimeSpeed}, {Shows(1)})");
            await Tap(Key.Space);
            Check(trains.TimeSpeed == 0 && Shows(0) && !Shows(1), "Space pauses");
            await Press("Time3");
            Check(trains.TimeSpeed == 10 && Shows(3), "a button makes it faster");
            await Tap(Key.Space);
            await Tap(Key.Space);
            Check(trains.TimeSpeed == 10, "after a pause it is as fast as before");
            await Tap(Key.Key1);
            Check(trains.TimeSpeed == 1 && Shows(1), "1 brings it back");
        }

        async Task TestSaving(Node main, TrackNetwork network, TrackTool tool)
        {
            var saves = main.GetNode<SaveView>("Saves");
            saves.Folder = $"user://test_saves_{OS.GetProcessId()}";
            string place = ProjectSettings.GlobalizePath(saves.Folder);
            var fleet = main.GetNode<FleetView>("Trains").Fleet;
            try
            {
                var rig = main.GetNode<CameraRig>("CameraRig");
                var (focus, size) = (rig.TargetFocus, rig.TargetSize);
                await Press("ShowSaves");
                await Press("SaveGame");
                Check(System.IO.Directory.GetFiles(place).Length == 1, "a button saves the game");
                int segments = network.Segments.Count, signals = network.Signals.Count;
                await Tap(Key.X);
                await ClickBuilding();
                await Tap(Key.Escape);
                network.Remove(network.Segments.Keys.ToList());
                rig.JumpTo(new Vector3(500, 0, 500), 300f);
                await Frames(2);
                Check(network.Segments.Count == 4 && network.Buildings.Count == 0, "then everything is torn down");
                await Press("Load0");
                Check(network.Segments.Count == segments && network.Signals.Count == signals && network.Buildings.Count == 1 && network.Platforms.Count == 1, "loading brings it back");
                Check(rig.TargetFocus.IsEqualApprox(focus) && rig.TargetSize == size && !main.GetNode<TrackPanel>("TrackPanel").Saves.Visible, "with the view it was saved with");
                foreach (var thing in new Action[] { () => network.RemoveBuilding(network.Buildings.Keys.Single()), () => network.RemovePlatform(network.Platforms.Keys.Single()) })
                    thing();
                foreach (bool pressed in new[] { true, false })
                    Send(new InputEventKey { Keycode = Key.S, PhysicalKeycode = Key.S, CtrlPressed = true, Pressed = pressed });
                await Frames(3);
                Check(System.IO.Directory.GetFiles(place).Length == 1 && !System.IO.File.ReadAllText(System.IO.Directory.GetFiles(place)[0]).Contains("Vsetín"), "Ctrl+S saves over it");
                await Press("ShowSaves");
                await Press("Delete0");
                Check(System.IO.Directory.GetFiles(place).Length == 1, "deleting asks first");
                await Press("Delete0");
                Check(System.IO.Directory.GetFiles(place).Length == 0, "and then deletes");
                await Press("ShowSaves");
            }
            finally
            {
                if (System.IO.Directory.Exists(place))
                    System.IO.Directory.Delete(place, true);
            }
        }

        async Task ClickAt(Vector2 screen, MouseButton button)
        {
            Send(new InputEventMouseMotion { Position = screen, GlobalPosition = screen });
            await Frames(2);
            foreach (bool pressed in new[] { true, false })
            {
                Send(new InputEventMouseButton
                {
                    Position = screen, GlobalPosition = screen, ButtonIndex = button, Pressed = pressed,
                });
                await Frames(2);
            }
        }
        // Events arrive in window pixels, which the viewport then scales.
        Vector2 OnScreen(Vector2 offset) => GetViewport().GetFinalTransform() *
            camera.UnprojectPosition(TrackMesher.ToWorld(origin + offset));
        Task Click(float x, float z, MouseButton button = MouseButton.Left) => ClickAt(OnScreen(new Vector2(x, z)), button);

        await Click(0, 0);
        Check(Laid() == 0 && tool.Start == null, "clicks do nothing while the tool is off");

        await Tap(Key.T);
        Check(tool.Mode == TrackMode.Lay, "T starts laying");
        await Click(-40, 0);
        await Click(20, 0);
        Check(Laid() == 1, "two clicks lay a track");
        await Click(80, 8);
        Check(Laid() == 2 && Joints() == 3, "a third click continues it");
        await Click(82, 60);
        Check(Laid() == 2, "an impossible curve is not built");

        await UndoKey();
        Check(Laid() == 1 && tool.Start == null, "Ctrl+Z undoes and ends the chain");
        await Click(20, 0);
        await Click(80, 8);
        Check(Laid() == 2 && Joints() == 3, "laying goes on from the old end after undo");

        await Click(0, 0, MouseButton.Right);
        Check(tool.Start == null && tool.Mode == TrackMode.Lay, "right-click ends the chain");
        var button = main.GetNode("TrackPanel").FindChild("Paint", true, false) as Button;
        await ClickAt(GetViewport().GetFinalTransform() * button!.GetGlobalRect().GetCenter(), MouseButton.Left);
        Check(tool.Mode == TrackMode.Paint && tool.Start == null && Laid() == 2,
            "the panel switches mode and lays nothing underneath");

        var window = GetWindow();
        var (windowSize, buttonSize) = (window.Size, button.Size);
        var (bar, tray) = ((Control)main.GetNode("TrackPanel").FindChild("Bar", true, false), (Control)main.GetNode("TrackPanel").FindChild("Options", true, false));
        window.Size = new Vector2I(1600, 900);
        await Frames(3);
        Check(GetViewport().GetVisibleRect().Size == new Vector2(1600, 900) && button.Size == buttonSize, "a larger window does not enlarge the interface");
        Check(Mathf.IsEqualApprox(bar.GetGlobalRect().End.Y, 900f) && Mathf.IsEqualApprox(bar.Size.X, 1600f)
            && Mathf.IsEqualApprox(tray.GetGlobalRect().End.Y, bar.GlobalPosition.Y), "the bar and the tray keep to the bottom edge");
        window.Size = windowSize;
        await Frames(3);

        async Task Press(string name)
        {
            var target = main.GetNode("TrackPanel").FindChild(name, true, false) as Button;
            Check(target!.IsVisibleInTree(), $"{name} is on the screen");
            await ClickAt(GetViewport().GetFinalTransform() * target.GetGlobalRect().GetCenter(), MouseButton.Left);
        }
        await Press("Catenary2");
        await Press("Tunnel");
        Check(rig.TargetFocus.Length() > 1500, "the tunnel button shows a tunnel");
        rig.JumpTo(new Vector3(origin.X, 0, origin.Y));
        await Frames(3);
        await Press("Signal");
        await Press("Signal10");
        await Press("Faster");
        var panel = main.GetNode<TrackPanel>("TrackPanel");
        Check(panel.SignalType == SignalType.SpeedBoard && panel.SignalSpeed == 90, "speed boards are chosen by icon and step");
        await Press("Signal0");
        await Press("SignalSpeed2");
        Check(panel.SignalSpeed == 60, "signals get their speed from a button");
        await Press("SignalSpeed0");
        await Press("Mount1");
        Check(panel.IsSignalHung, "they can be hung up");
        await Press("Mount0");
        await Press("Tracks");
        Check(tool.Mode == TrackMode.Paint, "a group opens with the tool used last");
        await Click(-10, 0);
        Check(network.Segments.Values.Where(s => !s.Fixed).All(s => s.Equipment.Catenary == Catenary.Ac25kV), "refit changes the whole piece");

        await Tap(Key.X);
        await Click(-10, 0);
        Check(Laid() == 0, "remove deletes the whole piece");
        await UndoKey();
        Check(Laid() == 2, "removed track comes back");

        var control = main.GetNode<SignalView>("Signals").Interlocking;
        await Tap(Key.N);
        await Click(-20, 3);
        Check(network.Signals.Count == 1 && Mathf.Cos(network.HeadingOf(network.Signals.Values.First())) > 0.9f,
            "a click on the right of the track places a signal for that direction");
        await Click(-20, -3);
        Check(network.Signals.Count == 2, "a click on the other side serves the other direction");
        await UndoKey();
        await Tap(Key.R);
        await Click(-20, 3);
        Check(network.Signals.Count == 2, "R turns the signal around");
        await UndoKey();
        await Tap(Key.R);

        await Tap(Key.C);
        await Click(-20, 3);
        await Click(80, 8);
        var signal = network.Signals.Values.Single();
        Check(control.RouteFrom(signal.Id) != null, "two clicks set a route to the track end");
        await Tap(Key.O);
        await Click(10, 0);
        Check(control.AspectOf(signal).Describe() == "Stůj" && control.Occupied.Count == 2, "occupying marks the section up to the signal");
        await Click(10, 0);
        Check(control.Routes.Count == 1 && control.Occupied.Count == 0, "freeing it keeps the route");
        await Tap(Key.C);
        Check(control.AspectOf(signal).Describe() == "Opakování návěsti Výstraha", "the route clears the signal");
        await Click(-20, 3);
        Check(control.Routes.Count == 0, "clicking the start signal again cancels the route");
        await Tap(Key.O);
        await Click(-32, 0);
        Check(control.Occupied.Count == 1, "track can be marked as occupied");
        await Click(-32, 0);
        Check(control.Occupied.Count == 0, "and as free");
        await Tap(Key.Escape);
        await Click(-20, 3);
        Check(tool.SelectedSignal == signal && panel.Info.Visible, "without a tool a click selects a signal");
        await Press("SelectedSignal1");
        await Press("SelectedSignalSpeed3");
        Check(network.Signals[signal.Id] is { Type: SignalType.Exit, Speed: 80 }, "its type and speed can be changed");
        var models = main.GetNode<SignalView>("Signals");
        bool IsShown(SignalMount mount) => models.GetChildren().OfType<SignalModel>().Count(m => !m.IsQueuedForDeletion() && m.Mount == mount) == 1;
        Check(IsShown(SignalMount.Ground), "it stands on the ground");
        await Press("SelectedMount1");
        Check(network.Signals[signal.Id].IsHung && !IsShown(SignalMount.Ground), "it can be hung from the catenary");
        await Press("SelectedMount0");
        Check(!network.Signals[signal.Id].IsHung && IsShown(SignalMount.Ground), "and put back");
        var (from, to) = (network.AnchorAt(origin, 1f), TrackAnchor.Free(origin + new Vector2(60, -20)));
        var branch = TrackPlanner.Plan(network, from, to);
        network.Build(from, to, branch.Curves, default);
        await Frames(2);
        await Press("SelectedSignal3");
        Check(network.Signals[signal.Id].Type == SignalType.Exit
            && panel.Info.FindChildren("*", "Label", true, false).OfType<Label>().Any(l => l.IsVisibleInTree() && l.Text.Contains("Před výhybkou")),
            $"it cannot become a block signal before a switch ({branch.Problem})");
        network.Undo();
        await Frames(2);
        await Press("SelectedSignal3");
        Check(network.Signals[signal.Id].Type == SignalType.Block, "without the switch it can");
        await Press("SelectedSignal1");
        await Press("TurnSignal");
        Check(tool.SelectedSignal is { } turned && turned.Ahead != signal.Ahead, "it can be turned and stays selected");
        await Press("TurnSignal");
        await Tap(Key.Escape);
        Check(!panel.Info.Visible, "Escape closes the window");

        await Tap(Key.N);
        await Press("Mount1");
        var mast = main.GetNode<TrackView>("Tracks").Overheads.Values.SelectMany(l => l.Hangs
                .Where(h => h.Along > 3f && h.Along < l.Segment.Curve.Length - 3f).Select(h => l.Segment.Curve.PointAt(h.Along)))
            .MinBy(p => p.DistanceTo(origin));
        var at = mast - origin;
        await Click(at.X + 3f, at.Y + 2f);
        Check(network.Signals.Count == 2 && network.Signals.Values.Count(s => s.IsHung
            && network.Nodes[s.NodeId].Position.DistanceTo(mast) < 0.1f) == 1, $"a click near a mast at {at} hangs a signal on it");
        await UndoKey();
        await Press("Mount0");
        await Tap(Key.Escape);

        var tracksView = main.GetNode<TrackView>("Tracks");
        int Standing() => tracksView.Overheads.Values.Sum(l => l.Supports.Count);
        int standing = Standing();
        var (line, pole) = tracksView.Overheads.Values.SelectMany(l => l.Supports.Select(s => (l, s)))
            .MinBy(m => m.l.Segment.Curve.PointAt(m.s.Along).DistanceTo(origin));
        var foot = line.Segment.Curve.PointAt(pole.Along) + TrackCurve.RightOf(line.Segment.Curve.HeadingAt(pole.Along)) * pole.Feet[0] - origin;
        int laid = Laid();
        await Tap(Key.X);
        await Click(foot.X, foot.Y);
        Check(Standing() == standing - 1 && Laid() == laid, "remove takes a mast, not the track beside it");
        await UndoKey();
        Check(Standing() == standing, "which undo puts back");
        await Tap(Key.Escape);

        await Tap(Key.X);
        int tracks = Laid();
        await Click(-20, 2.5f);
        Check(network.Signals.Count == 0 && Laid() == tracks, "remove picks the signal, not the track");

        await Tap(Key.T);
        await Click(-40, 6);
        Check(tool.Start?.Guide != null && Mathf.Abs(tool.Start.Position.Y - origin.Y - 5) < 0.6f, "the start snaps beside the track");
        await Click(82, 13);
        Check(Laid() == 2 * tracks, "a parallel track is laid along the whole neighbour");
        await UndoKey();
        Check(Laid() == tracks, "and undone in one step");

        // Press, move, release.
        var screen = OnScreen(new Vector2(-40, -50));
        Send(new InputEventMouseMotion { Position = screen, GlobalPosition = screen });
        await Frames(2);
        Send(new InputEventMouseButton { Position = screen, GlobalPosition = screen, ButtonIndex = MouseButton.Left, Pressed = true });
        await Frames(2);
        screen = OnScreen(new Vector2(40, -50));
        Send(new InputEventMouseMotion { Position = screen, GlobalPosition = screen });
        await Frames(2);
        Send(new InputEventMouseButton { Position = screen, GlobalPosition = screen, ButtonIndex = MouseButton.Left, Pressed = false });
        await Frames(2);
        Check(Laid() == tracks + 1, "dragging lays a track");
        await UndoKey();
        await Click(-40, -50);
        await Click(40, -50);
        await Click(0, 0, MouseButton.Right);
        await Click(-40, -45);
        await Click(40, -45);
        await Click(0, 0, MouseButton.Right);
        Check(Laid() == tracks + 2, "two parallel tracks for a crossover");
        await Tap(Key.P);
        await Press("Catenary3");
        await Click(0, -45);
        Catenary WireAt(float x) => network.Segments[network.Find(origin + new Vector2(x, -45), 1f)!.Value.SegmentId].Equipment.Catenary;
        Check(WireAt(0) == Catenary.Neutral, "a click makes a neutral section");
        var beyond = new TrackCurve(origin + new Vector2(40, -45), 0f, 60f, 0f);
        network.Build(network.AnchorAt(beyond.Start, 1f), TrackAnchor.Free(beyond.End), [beyond], new TrackEquipment(Catenary.Ac25kV));
        await Frames(3);
        var boards = main.GetNode<SignalView>("Signals").ElectricSigns;
        Check(boards.Signs.Count() == 3, $"signs appear by themselves where the wire goes on ({boards.Signs.Count()})");
        var board = boards.Signs.First();
        Check(boards.FindUnder(camera.UnprojectPosition(boards.PlaceOf(board)), camera) != null, "the mouse finds them");
        await UndoKey();
        await UndoKey();
        Check(WireAt(0) == Catenary.Ac25kV && boards.Signs.Count() == 0, "undo takes both back");
        await Press("Catenary2");
        var fleet = main.GetNode<FleetView>("Trains").Fleet;
        await Tap(Key.L);
        await Click(0, -50);
        await Click(5, -50);
        Check(fleet.Trains.Count == 1, "one click places a locomotive, a second one does not fit there");
        await Tap(Key.X);
        await Click(35, -50);
        Check(Laid() == tracks + 2, "track under a locomotive is not removed");
        await Click(0, -50);
        Check(fleet.Trains.Count == 0 && Laid() == tracks + 2, "remove takes the locomotive, not its track");
        await Tap(Key.L);
        await Click(0, -50);
        await UndoKey();
        Check(fleet.Trains.Count == 0 && Laid() == tracks + 2, "undo takes back the locomotive before any track");
        await Press("Vehicle362_regiojet");
        await Press("Car0");
        await Press("Vehicle362_cd");
        Check(panel.Vehicles.SequenceEqual([VehicleType.EsoRegioJet, VehicleType.EsoCeskeDrahy]), "the planner adds and takes away vehicles");
        await Press("Family1");
        await Press("Vehiclebpee_cd");
        Check(panel.Vehicles.Count == 3 && panel.Vehicles[2] == VehicleType.Bpee, "it offers coaches in a group of their own");
        await Press("KindPassenger1");
        await Press("Vehicleeas_cdc");
        await Press("ModelFreight1");
        await Press("Vehiclermms_elzel");
        Check(panel.Vehicles.Skip(3).SequenceEqual([VehicleType.OpenWagon, VehicleType.FlatWagon]), "and freight wagons in another");
        await Press("Car4");
        await Press("Car3");
        await Press("KindPassenger0");
        await Press("Family0");
        await Press("KindElectric1");
        await Press("Vehicle754_white");
        await Press("KindElectric0");
        await Press("ModelElectric1");
        await Press("Vehicle163_green");
        Check(panel.Vehicles.Skip(3).SequenceEqual([VehicleType.BrejlovecWhiteCabs, VehicleType.PershingGreen]), "and locomotives by their drive, class and livery");
        await Press("ModelElectric2");
        await Press("Vehicle193_db");
        Check(panel.Vehicles[^1] == VehicleType.VectronDb, "the Vectron in its other liveries");
        await Press("ModelElectric4");
        await Press("Vehicle210_red");
        await Press("KindElectric1");
        await Press("ModelDiesel2");
        await Press("Vehicle7427_cdc");
        Check(panel.Vehicles.Skip(6).SequenceEqual([VehicleType.Zehlicka210Red, VehicleType.KocourRebuilt]), "and shunting locomotives");
        for (int i = 7; i >= 5; i--)
            await Press($"Car{i}");
        await Press("KindElectric2");
        await Press("Vehicle810_cd");
        await Press("ModelRailcar2");
        await Press("Vehicle8142_cd");
        await Press("ModelRailcar1");
        await Press("Vehicle814_cd");
        Check(panel.Vehicles.Count == 11 && panel.Vehicles.Skip(6).SequenceEqual([.. VehicleType.RegionovaTrio.Unit, .. VehicleType.Regionova814.Unit]), "units are added as a whole");
        await Press("Car7");
        Check(panel.Vehicles.Skip(6).SequenceEqual(VehicleType.Regionova814.Unit), "and removed as a whole");
        await Press("Car7");
        await Press("Car5");
        for (int i = 4; i >= 2; i--)
            await Press($"Car{i}");
        await Click(-15, -50);
        var train = fleet.Trains.Values.Single();
        Check(train.Vehicles.Count == 2 && tool.SelectedTrain == train, "the planned train is placed and selected");
        var view = main.GetNode<FleetView>("Trains");
        Check(train.Cars.All(c => !view.IsWarned(c.Id)), "locomotives under the right wire carry no warning");
        network.SetEquipment(train.Segments.ToList(), default);
        Check(train.Cars.All(c => view.IsWarned(c.Id)), "without the wire they do");
        network.Undo();
        Check(train.Cars.All(c => !view.IsWarned(c.Id)), "until it is back");
        var sound = main.GetNode<TrainSound>($"Trains/Sound{train.Id}");
        Check(!sound.Playing, "a standing train is silent");
        await Press("SendTrain");
        Check(tool.Mode == TrackMode.Destination, "its trip can be planned at once");
        await Click(12, -50);
        Check(train.Trip is { Destination.NodeId: null } && tool.Mode == TrackMode.Off, "a click on the track sends it there");
        await Press("SendTrain");
        await Click(40, -50);
        Check(train.Trip != null && tool.Mode == TrackMode.Off && tool.SelectedTrain == train, "a click on the track end sends it off");
        for (int i = 0; i < 600 && train.Speed < 1f; i++)
            await Frames(1);
        Check(sound.Playing && sound.IsSettingOff, "it is heard setting off");
        for (int i = 0; i < 3000 && train.Trip != null; i++)
            await Frames(1);
        var middle = fleet.StancesOf(train)[0].Middle;
        Check(new Vector2(sound.Position.X, sound.Position.Z).DistanceTo(middle) < 0.1f, "the sound goes with the train");
        for (int i = 0; i < 600 && sound.Playing; i++)
            await Frames(1);
        Check(!sound.Playing, "and ends when it stands");
        Check(train.Notice == "V cíli" && fleet.StancesOf(train)[0].Front.X > origin.X + 25, "it drives there by itself");
        Check(train.Driven > 25 && train.DrivingTime > 5, $"its statistics grow ({train.Driven:0} m in {train.DrivingTime:0} s)");

        var film = main.GetNode<FilmView>("Film");
        await Press("FilmTrain");
        Check(film.Train == train && !panel.Visible && GetViewport().GetCamera3D() != camera, "a button starts the film view");
        Check(GetViewport().GetAudioListener3D() == null, "which hears from its camera");
        foreach (var shot in Enum.GetValues<FilmShot>())
        {
            await Tap(Key.Key1 + (int)shot);
            Check(film.Shot == shot && GetViewport().GetCamera3D().Position.Y > 1f, $"it shows the train by {shot}");
            if (shot != FilmShot.Cab)
                continue;
            var eye = GetViewport().GetCamera3D().GlobalPosition;
            var stance = fleet.StancesOf(train)[0];
            float ahead = (new Vector2(eye.X, eye.Z) - stance.Middle).Dot((stance.Front - stance.Rear).Normalized()) * (train.IsReversed ? -1f : 1f);
            Check(ahead is > 6.8f and < 7.3f, $"from inside, just behind the windscreen ({ahead:0.0} m from the middle)");
            Check(CountCabs(main) == 1, "in a cab that is there only for that");
        }
        int before = Laid();
        await Tap(Key.X);
        await UndoKey();
        Check(tool.Mode == TrackMode.Off && Laid() == before && fleet.Trains.Count == 1, "nothing can be built or undone meanwhile");
        await Tap(Key.K);
        await Frames(1);
        Check(film.Train == null && panel.Visible && GetViewport().GetCamera3D() == camera && CountCabs(main) == 0, "K leaves it again");
        Check(GetViewport().GetAudioListener3D() == rig.GetNode("Listener"), "and the view from above hears again");
        await Tap(Key.K);
        Check(film.Train == train, "and K starts it");
        await Tap(Key.Escape);
        Check(film.Train == null && tool.SelectedTrain == train, "Escape leaves it with the train still selected");
        rig.JumpTo(new Vector3(origin.X, 0, origin.Y));
        await Frames(3);

        var roster = panel.Roster;
        int Rows() => roster.FindChildren("Row*", nameof(Button), true, false).Count;
        await Tap(Key.F);
        Check(roster.Visible && Rows() == 2, "F lists every vehicle");
        await Press("Filter3");
        Check(Rows() == 0, "no wagons are parked");
        await Press("Filter0");
        await Press("Uncouple1");
        Check(fleet.Trains.Count == 2 && train.Cars.Count == 1 && Rows() == 2, "a click between two vehicles uncouples them");
        var other = fleet.Trains.Values.Single(t => t != train);
        await Press($"Row{other.Cars[0].Id}");
        Check(tool.SelectedTrain == other, "a click in the list selects a vehicle");
        await Press($"Row{train.Cars[0].Id}");
        rig.JumpTo(new Vector3(origin.X, 0, origin.Y));
        await Press("CloseRoster");
        Check(!roster.Visible, "the list can be closed");
        await Press("CoupleTrain");
        Check(tool.Mode == TrackMode.Couple, "a train can be sent to couple");
        var target = fleet.StancesOf(other)[0].Middle - origin;
        await Click(target.X, target.Y);
        // It stands right beside it, so they may be joined by now.
        Check((fleet.Trains.Count == 1 || train.Trip?.Destination.CoupleTo == other.Id) && tool.Mode == TrackMode.Off, "with a click on what it is to fetch");
        for (int i = 0; i < 100 && fleet.Trains.Count > 1; i++)
        {
            fleet.Advance(0.1f);
            await Frames(1);
        }
        Check(fleet.Trains.Count == 1 && train.Cars.Count == 2 && tool.SelectedTrain == train, "and they are one train again");
        await Press("RemoveTrain");
        Check(fleet.Trains.Count == 0 && !panel.Info.Visible, "the window can remove it");
        await Tap(Key.V);
        await Click(0, -47.5f);
        Check(tool.Mode == TrackMode.Crossover && Laid() == tracks + 6, "one click builds a crossover");
        for (int i = 0; i < 3; i++)
            await UndoKey();
        Check(Laid() == tracks, "which undoes in one step");

        await Press("Stations");
        Check(tool.Mode == TrackMode.Platform, "stations open with platforms");
        await Press("PlatformStyle1");
        await Click(-35, 3);
        await Click(15, 3);
        Check(network.Platforms.Values.SingleOrDefault() is { HasRoof: true, Style: StationStyle.Modern } built && built.Length > 45, "two clicks build a platform");
        await Tap(Key.M);
        await Press("CrosswalkStyle1");
        await Click(-10, -4);
        await Click(-10, 4);
        Check(network.Crosswalks.Values.SingleOrDefault() is { Style: StationStyle.Old }, "and two more a crosswalk");
        await Tap(Key.X);
        await Click(-10, 0);
        Check(network.Crosswalks.Count == 0 && Laid() == tracks, "remove takes the crosswalk, not the track under it");
        await Click(0, 4);
        Check(network.Platforms.Count == 0 && Laid() == tracks, "and the platform");
        for (int i = 0; i < 4; i++)
            await UndoKey();
        Check(network.Platforms.Count == 0 && network.Crosswalks.Count == 0 && Laid() == tracks, "all of which undoes");
        await Tap(Key.Escape);

        await TestStation(main, network, tool);
        await TestPlants(main, network, tool);
        await TestTime(main);
        await TestSaving(main, network, tool);

        // A still mouse must cost nothing, a moved camera must still update the preview.
        await Tap(Key.X);
        var still = OnScreen(new Vector2(0, 0));
        Send(new InputEventMouseMotion { Position = still, GlobalPosition = still });
        await Frames(60);
        ulong Shown() => tool.GetChild(0).GetChildCount() > 0 ? tool.GetChild(0).GetChild(0).GetInstanceId() : 0;
        ulong shown = Shown();
        await Frames(5);
        Check(shown != 0 && Shown() == shown, "the preview is left alone while nothing moves");
        main.GetNode<CameraRig>("CameraRig").ZoomBy(1);
        await Frames(5);
        Check(Shown() != shown, "and follows the camera");
        main.GetNode<CameraRig>("CameraRig").ZoomBy(-1);
        await Frames(60);
        await Tap(Key.Escape);
        Check(tool.Mode == TrackMode.Off, "Escape leaves the tool");
    }

    private static int CountCabs(Node main) => main.FindChildren("*", "", true, false).OfType<CabModel>().Count();

    private async Task UndoKey()
    {
        foreach (bool pressed in new[] { true, false })
        {
            Send(new InputEventKey { Keycode = Key.Z, PhysicalKeycode = Key.Y, CtrlPressed = true, Pressed = pressed });
            await Frames(2);
        }
    }

    /// <summary>Holds a real key and checks which way the view travels on screen.</summary>
    private async Task CheckKeyMovesScreen(CameraRig rig, Key key, Vector2 expected)
    {
        var camera = rig.GetNode<Camera3D>("Camera");
        var before = rig.TargetFocus;
        SendKey(key, true);
        await Frames(10);
        SendKey(key, false);
        await Frames(2);
        var moved = camera.UnprojectPosition(rig.TargetFocus) - camera.UnprojectPosition(before);
        Check(moved.Length() > 0.01f && moved.Normalized().Dot(expected) > 0.99f, $"{key} moves view {expected}, got {moved}");
    }

    private async Task Tap(Key key)
    {
        SendKey(key, true);
        await Frames(2);
        SendKey(key, false);
        await Frames(2);
    }

    private static void Send(InputEvent @event)
    {
        using (@event)
            Input.ParseInputEvent(@event);
    }

    private static void SendKey(Key key, bool pressed) =>
        Send(new InputEventKey { PhysicalKeycode = key, Keycode = key, Pressed = pressed });

    private async Task Frames(int count)
    {
        for (int i = 0; i < count; i++)
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    private void Check(bool passed, string name)
    {
        GD.Print($"{(passed ? "ok  " : "FAIL")} {name}");
        if (!passed)
            _failures++;
    }
}
