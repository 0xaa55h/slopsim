using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// The shunting locomotives to look at, and what their drivers see both ways. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/ShunterDemo.tscn -- /some/folder
/// </summary>
public partial class ShunterDemo : Node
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

    private async Task Run()
    {
        // Screenshots wait for frames that would otherwise not be drawn.
        OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        var network = main.GetNode<TrackView>("Tracks").Network;
        var fleet = main.GetNode<FleetView>("Trains").Fleet;
        void Lay(float z, bool isWired)
        {
            var curve = new TrackCurve(new Vector2(-150, z), 0f, 300, 0f);
            network.Build(TrackAnchor.Free(curve.Start), TrackAnchor.Free(curve.End), [curve], new TrackEquipment(isWired ? Catenary.Dc3kV : default));
        }
        Train Place(float x, float z, params VehicleType[] vehicles) => fleet.Place(network.Find(new Vector2(x, z), 6f)!.Value, true, vehicles);
        // Without a wire nothing stands before the camera.
        Lay(0, false);
        VehicleType[] types = [VehicleType.Kocour, VehicleType.KocourRebuilt, VehicleType.Zehlicka210, VehicleType.Zehlicka210Red, VehicleType.Zehlicka111];
        for (int i = 0; i < types.Length; i++)
            Place(-80 + 40 * i, 0, types[i]);
        Lay(60, true);
        var pushed = Place(40, 60, VehicleType.Zehlicka111, VehicleType.OpenWagon, VehicleType.OpenWagon);
        Lay(120, false);
        Train[] trains = [Place(-60, 120, VehicleType.Kocour, VehicleType.FlatWagon, VehicleType.OpenWagon), Place(40, 120, VehicleType.KocourRebuilt, VehicleType.OpenWagon, VehicleType.FlatWagon), pushed];

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        async Task Shoot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.4), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folders[0]}/shunter_{name}.png");
        }
        await Shoot("game");
        var camera = new Camera3D { Fov = 35f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            // Like the pictures they were modelled on.
            ("742", new(-64f, 3.4f, 11f), new(-79.5f, 2f, 0)), ("742_end", new(-67.5f, 3.2f, 3.5f), new(-74f, 2.2f, 0)), ("742_above", new(-72f, 11f, 9f), new(-79f, 2.6f, 0)),
            ("7427", new(-58f, 3.6f, 13f), new(-41f, 2f, 0)), ("7427_front", new(-26f, 3.6f, 9f), new(-39f, 2.2f, 0)), ("7427_cab", new(-43f, 4.6f, 5.5f), new(-37.5f, 3.2f, 0.5f)),
            ("210", new(16f, 3.6f, 11f), new(0.5f, 2f, 0)), ("210_end", new(12f, 3.0f, 3.5f), new(6f, 2.0f, 0)), ("210_cab", new(5f, 5.4f, 6f), new(0f, 3.2f, 0)),
            ("210_red", new(24f, 3.4f, 11f), new(39f, 2f, 0)), ("111", new(62f, 5f, 72f), new(50f, 2f, 60)), ("train", new(-30f, 5f, 134f), new(-52f, 1.6f, 120)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot(name);
        }
        // Straight from the side.
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        var view = GetViewport().GetVisibleRect().Size;
        foreach (var (name, x, width) in new[] { ("742", -80f, 14f), ("7427", -40f, 14f), ("210", 0f, 14.8f), ("210_red", 40f, 14.8f) })
        {
            camera.Size = width * view.Y / view.X;
            foreach (var (side, way) in new[] { ("right", 1f), ("left", -1f) })
            {
                camera.LookAtFromPosition(new Vector3(x, 2.3f, way * 9f), new Vector3(x, 2.3f, 0f));
                await Shoot($"{name}_from_{side}");
            }
        }
        // Backwards, out of the same cab.
        camera.Projection = Camera3D.ProjectionType.Perspective;
        camera.Fov = 60f;
        foreach (var (name, x) in new[] { ("742", -80f), ("7427", -40f), ("210", 0f) })
        {
            var train = fleet.Trains.Values.First(t => fleet.StancesOf(t)[0].Middle.DistanceTo(new Vector2(x, 0f)) < 2f);
            var cab = main.GetNode<FleetView>("Trains").LeaderOf(train).Model.OpenCab(true)!;
            camera.GlobalTransform = cab.GlobalTransform * cab.Eye;
            await Shoot($"cab_rear_{name}");
            cab.Free();
        }
        camera.QueueFree();
        var film = main.GetNode<FilmView>("Film");
        foreach (var (name, train) in new[] { ("742", trains[0]), ("7427", trains[1]), ("111", trains[2]) })
        {
            film.Start(train);
            film.Show(FilmShot.Cab);
            await Shoot($"cab_{name}");
            film.Stop();
        }
        GetTree().Quit();
    }
}
