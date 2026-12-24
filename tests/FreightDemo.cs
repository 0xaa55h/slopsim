using System.Threading.Tasks;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Freight wagons and the later liveries of the Vectron to look at. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/FreightDemo.tscn -- /some/folder
/// </summary>
public partial class FreightDemo : Node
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
        void Place(float x, float z, params VehicleType[] vehicles) => fleet.Place(network.Find(new Vector2(x, z), 6f)!.Value, true, vehicles);
        // Without a wire nothing stands before the camera.
        Lay(0, false);
        Place(-60, 0, VehicleType.VectronCities);
        Place(-20, 0, VehicleType.VectronDb);
        Place(20, 0, VehicleType.OpenWagon);
        Place(60, 0, VehicleType.FlatWagon);
        Lay(60, true);
        Place(0, 60, VehicleType.VectronDb, VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.FlatWagon, VehicleType.FlatWagon, VehicleType.OpenWagon);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        async Task Shoot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.4), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folders[0]}/freight_{name}.png");
        }
        await Shoot("game");
        var camera = new Camera3D { Fov = 35f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            // Like the pictures they were modelled on.
            ("cities", new(-38f, 3.6f, 11f), new(-57f, 2f, 0)), ("cities_cab", new(-47.6f, 2.8f, 5f), new(-51.6f, 2.3f, 0.6f)),
            ("db", new(1f, 2.6f, 9f), new(-17f, 2f, 0)), ("db_head", new(-3f, 2.4f, 1.5f), new(-11f, 2.1f, 0)),
            ("open", new(9f, 3.0f, 14f), new(19f, 1.8f, 0)), ("open_above", new(30f, 9f, 10f), new(20.5f, 1.8f, 0)),
            ("open_end", new(32f, 2.6f, 4f), new(26.5f, 1.9f, 0)), ("flat", new(70f, 3.4f, 13f), new(60f, 1.0f, 0)),
            ("flat_left", new(51f, 2.6f, 7f), new(55f, 1.2f, 0)), ("train", new(56f, 7f, 78f), new(8f, 1.5f, 60)), ("coupled", new(20f, 3f, 68f), new(15f, 1.6f, 60)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot(name);
        }
        // Straight from the side.
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        var view = GetViewport().GetVisibleRect().Size;
        foreach (var (name, x, width) in new[] { ("cities", -60f, 19.4f), ("db", -20f, 19.4f), ("open", 20f, 15f), ("flat", 60f, 15f) })
        {
            camera.Size = width * view.Y / view.X;
            foreach (var (side, way) in new[] { ("right", 1f), ("left", -1f) })
            {
                camera.LookAtFromPosition(new Vector3(x, 2.3f, way * 9f), new Vector3(x, 2.3f, 0f));
                await Shoot($"{name}_{side}");
            }
        }
        GetTree().Quit();
    }
}
