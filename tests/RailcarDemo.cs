using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// The railcars and units for local lines to look at, and what their drivers see. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/RailcarDemo.tscn -- /some/folder
/// </summary>
public partial class RailcarDemo : Node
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
        Lay(0, false);
        Place(-80, 0, VehicleType.Orchestrion);
        Place(-40, 0, VehicleType.Trailer010);
        Place(5, 0, [.. VehicleType.Regionova814.Unit]);
        var trio = Place(70, 0, [.. VehicleType.RegionovaTrio.Unit]);
        Lay(60, false);
        var local = Place(0, 60, VehicleType.Orchestrion, VehicleType.Trailer010);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        async Task Shoot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.4), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folders[0]}/railcar_{name}.png");
        }
        await Shoot("game");
        var camera = new Camera3D { Fov = 35f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            // Like the pictures they were modelled on.
            ("810", new(-64f, 3.2f, 8.5f), new(-78.5f, 2f, 0)), ("810_end", new(-68f, 2.9f, 3f), new(-73.5f, 1.9f, 0)), ("810_above", new(-72f, 9f, 9f), new(-79f, 2.4f, 0)),
            ("trio", new(105f, 3.8f, 11f), new(80f, 2f, 0)), ("trio_end", new(97.5f, 3.0f, 3.2f), new(91.2f, 2.0f, 0)), ("trio_joint", new(80f, 3.4f, 9f), new(73f, 2.0f, 0)),
            ("unit", new(29f, 3.6f, 10f), new(8f, 2f, 0)), ("unit_rear", new(-20f, 3.4f, 9f), new(-5f, 2f, 0)), ("010", new(-52f, 3.2f, 8f), new(-41f, 2f, 0)),
            ("train", new(22f, 4f, 70f), new(3f, 1.8f, 60)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot(name);
        }
        // Straight from the side.
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        var view = GetViewport().GetVisibleRect().Size;
        foreach (var (name, x, width) in new[] { ("810", -80f, 14.4f), ("010", -40f, 14.4f), ("unit", 5f, 29f), ("trio", 70f, 43f) })
        {
            camera.Size = width * view.Y / view.X;
            foreach (var (side, way) in new[] { ("right", 1f), ("left", -1f) })
            {
                camera.LookAtFromPosition(new Vector3(x, 2.3f, way * 9f), new Vector3(x, 2.3f, 0f));
                await Shoot($"{name}_from_{side}");
            }
        }
        camera.QueueFree();
        var film = main.GetNode<FilmView>("Film");
        foreach (var (name, train) in new[] { ("810", local), ("trio", trio) })
        {
            film.Start(train);
            film.Show(FilmShot.Cab);
            await Shoot($"cab_{name}");
            film.Stop();
        }
        GetTree().Quit();
    }
}
