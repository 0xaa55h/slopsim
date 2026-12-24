using System.Linq;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tools;

/// <summary>
/// Draws every vehicle from both sides into icons/vehicles, all to the same scale. Run after changing a model:
/// godot-mono --path . res://tools/VehiclePictures.tscn
/// </summary>
public partial class VehiclePictures : Node
{
    public override async void _Ready()
    {
        OS.LowProcessorUsageMode = false;
        foreach (var type in VehicleType.Every)
        {
            var size = new Vector2I(Mathf.RoundToInt(type.Length * VehicleType.PicturePixels), Mathf.RoundToInt(VehicleType.PictureHeight * VehicleType.PicturePixels));
            var viewport = new SubViewport
            {
                // Drawn larger and then reduced, for smooth edges.
                Size = size * 4, TransparentBg = true, OwnWorld3D = true, RenderTargetUpdateMode = SubViewport.UpdateMode.Always,
                Msaa3D = Viewport.Msaa.Msaa4X,
            };
            AddChild(viewport);
            viewport.AddChild(new WorldEnvironment
            {
                Environment = new Environment
                {
                    BackgroundMode = Environment.BGMode.Color, BackgroundColor = Colors.Transparent, AmbientLightSource = Environment.AmbientSource.Color,
                    AmbientLightColor = Colors.White, AmbientLightEnergy = 0.6f,
                },
            });
            var model = type.CreateModel();
            viewport.AddChild(model);
            float pivot = type.PivotSpacing / 2f;
            model.Stand(new Stance(new Vector2(-pivot, 0f), Mathf.Pi, new Vector2(pivot, 0f), Mathf.Pi, 0), false);
            var camera = new Camera3D { Projection = Camera3D.ProjectionType.Orthogonal, Size = VehicleType.PictureHeight };
            viewport.AddChild(camera);
            var light = new DirectionalLight3D { LightEnergy = 0.9f };
            viewport.AddChild(light);
            // The model faces left, so the camera to the south sees its left side.
            foreach (var (side, way) in new[] { ("left", 1f), ("right", -1f) })
            {
                float middle = TrackView.RailTop + VehicleType.PictureHeight / 2f;
                camera.LookAtFromPosition(new Vector3(0f, middle, way * 20f), new Vector3(0f, middle, 0f));
                light.LookAtFromPosition(new Vector3(0f, 25f, way * 25f), Vector3.Zero);
                for (int i = 0; i < 4; i++)
                    await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
                var image = viewport.GetTexture().GetImage();
                image.Resize(size.X, size.Y, Image.Interpolation.Lanczos);
                image.SavePng(ProjectSettings.GlobalizePath($"res://icons/vehicles/{type.Icon}_{side}.png"));
            }
            viewport.QueueFree();
        }
        GetTree().Quit();
    }
}
