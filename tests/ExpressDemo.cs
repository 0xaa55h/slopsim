using System.Linq;
using System.Threading.Tasks;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// The Vectron and its ComfortJet coaches to look at. Saves screenshots and quits if given a folder:
/// godot-mono --path . res://tests/ExpressDemo.tscn -- /some/folder
/// </summary>
public partial class ExpressDemo : Node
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
        void Lay(Vector2 from, float length, float curvature, bool isWired = true)
        {
            var curve = new TrackCurve(from, 0f, length, curvature);
            network.Build(TrackAnchor.Free(curve.Start), TrackAnchor.Free(curve.End), [curve], new TrackEquipment(isWired ? Catenary.Dc3kV : default));
        }
        Train Place(float x, float z, params VehicleType[] vehicles) => fleet.Place(network.Find(new Vector2(x, z), 6f)!.Value, true, vehicles);
        // Without a wire nothing stands before the camera.
        Lay(new(-150, 0), 300, 0f, false);
        Place(0, 0, VehicleType.Vectron);
        Lay(new(-150, 60), 300, 0f);
        var express = Place(0, 60, VehicleType.Vectron, VehicleType.Bmpz, VehicleType.Bmpz, VehicleType.Bmpz);
        Lay(new(-150, 120), 160, 1 / 190f);
        Place(-65, 139, VehicleType.Vectron, VehicleType.Bmpz, VehicleType.Bmpz);

        var folders = OS.GetCmdlineUserArgs();
        if (folders.Length == 0)
            return;
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        var camera = new Camera3D { Fov = 35f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        async Task Shoot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.4), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folders[0]}/express_{name}.png");
        }

        // The express is 98.5 m long with its middle at 0, so the locomotive's is at 39.8 m and the first coach's at 17 m.
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("front", new(21f, 3.6f, 7.5f), new(5.5f, 2.2f, 0)), ("head_on", new(21, 2.2f, 0.6f), new(8, 2.2f, 0)),
            ("white_end", new(-19f, 3.4f, 7.5f), new(-5.5f, 2.2f, 0)), ("above", new(9, 11f, 13), new(0, 2.6f, 0)),
            ("bogie", new(6, 1.4f, 6), new(5f, 1.2f, 0)), ("corner", new(12.4f, 2.6f, 4.2f), new(8.4f, 2.3f, 0.6f)),
            ("train", new(72, 6f, 76), new(34, 1.8f, 60)), ("joint", new(6f, 3f, 68), new(3.8f, 2.2f, 60)),
            ("coach_end", new(-58f, 3f, 65), new(-48, 2.3f, 60)), ("door", new(5.5f, 2.6f, 65.5f), new(7f, 2.0f, 60)),
            ("coupled", new(34f, 3f, 70), new(30f, 2.2f, 60)), ("bend", new(-28, 9f, 112), new(-55, 1.5f, 134)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shoot(name);
        }
        // Straight from the side, like the photographs they were measured on.
        camera.Projection = Camera3D.ProjectionType.Orthogonal;
        var view = GetViewport().GetVisibleRect().Size;
        foreach (var (name, x, z, width) in new[] { ("loco", 0f, 0f, 19.4f), ("coach", 17.1f, 60f, 27f) })
        {
            camera.Size = width * view.Y / view.X;
            foreach (var (side, way) in new[] { ("right", 1f), ("left", -1f) })
            {
                camera.LookAtFromPosition(new Vector3(x, 2.5f, z + way * 9f), new Vector3(x, 2.5f, z));
                await Shoot($"{name}_{side}");
            }
        }
        camera.QueueFree();
        var film = main.GetNode<FilmView>("Film");
        film.Start(express);
        film.Show(FilmShot.Cab);
        await Shoot("cab");
        GetTree().Quit();
    }
}
