using System.Collections.Generic;
using Godot;

namespace Slopsim.Signals;

/// <summary>Materials of the lights, shared by all signals. Flashing lights share one too, so they flash together.</summary>
public sealed class SignalPaint
{
    public static readonly Color Yellow = new(1f, 0.78f, 0.1f);
    public static readonly Color Green = new(0.15f, 1f, 0.35f);
    public static readonly Color Red = new(1f, 0.12f, 0.1f);
    public static readonly Color White = new(1f, 1f, 0.95f);
    public static readonly Color Blue = new(0.25f, 0.45f, 1f);

    // SŽ D1: about 54 and 108 flashes per minute, lit half the time.
    private const double SlowPerSecond = 54 / 60.0;
    private const double FastPerSecond = 108 / 60.0;

    private sealed record Light(Color Color, Lamp Lamp, StandardMaterial3D Lens, StandardMaterial3D Halo)
    {
        public bool IsLit { get; set; } = true;
    }

    private readonly Dictionary<(Color, Lamp), Light> _lights = new();
    private readonly GradientTexture2D _haloShape = new()
    {
        Gradient = new Gradient { Colors = [Colors.White, new Color(1f, 1f, 1f, 0f)], Offsets = [0f, 1f] },
        Fill = GradientTexture2D.FillEnum.Radial,
        FillFrom = new Vector2(0.5f, 0.5f),
        FillTo = new Vector2(1f, 0.5f),
    };

    public (Material Lens, Material Halo) For(Color color, Lamp lamp)
    {
        if (!_lights.TryGetValue((color, lamp), out var light))
        {
            _lights[(color, lamp)] = light = new Light(color, lamp,
                new StandardMaterial3D
                {
                    AlbedoColor = color,
                    ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
                },
                new StandardMaterial3D
                {
                    AlbedoColor = color,
                    AlbedoTexture = _haloShape,
                    ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
                    Transparency = BaseMaterial3D.TransparencyEnum.Alpha,
                    // Makes lights readable from high above; nearby it would only hide the signal.
                    DistanceFadeMode = BaseMaterial3D.DistanceFadeModeEnum.PixelAlpha,
                    DistanceFadeMinDistance = 0f, DistanceFadeMaxDistance = 70f,
                });
        }
        return (light.Lens, light.Halo);
    }

    public void Flash(double seconds)
    {
        foreach (var light in _lights.Values)
        {
            if (light.Lamp == Lamp.On)
                continue;
            double rate = light.Lamp == Lamp.Slow ? SlowPerSecond : FastPerSecond;
            bool lit = seconds * rate % 1.0 < 0.5;
            if (lit == light.IsLit)
                continue;
            light.IsLit = lit;
            light.Lens.AlbedoColor = lit ? light.Color : light.Color.Darkened(0.8f);
            light.Halo.AlbedoColor = light.Color with { A = lit ? 1f : 0f };
        }
    }
}
