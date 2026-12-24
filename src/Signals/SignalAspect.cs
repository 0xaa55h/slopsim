using Godot;

namespace Slopsim.Signals;

public enum Lamp { Off, On, Slow, Fast }

/// <summary>
/// What a signal shows, following SŽ D1 articles 112, 113, 115, 120 and 121. White beside another
/// light tells that what is expected comes sooner than within braking distance.
/// <paramref name="Speed"/> adds the stripes or number under the lower yellow light,
/// <paramref name="Expect120"/> the yellow number above the upper light.
/// </summary>
public readonly record struct SignalAspect(
    Lamp UpperYellow = Lamp.Off,
    Lamp Green = Lamp.Off,
    Lamp Red = Lamp.Off,
    Lamp White = Lamp.Off,
    Lamp LowerYellow = Lamp.Off,
    Lamp Blue = Lamp.Off,
    int Speed = 0,
    bool Expect120 = false)
{
    private static readonly int[] SignalledSpeeds = [120, 100, 80, 60, 40];

    public static readonly SignalAspect Dark = default;
    public static readonly SignalAspect Stop = new(Red: Lamp.On);
    public static readonly SignalAspect ShuntingAllowed = new(White: Lamp.On);
    public static readonly SignalAspect ShuntingForbidden = new(Blue: Lamp.On);
    /// <summary>The light added to an ETCS stop marker.</summary>
    public static readonly SignalAspect EtcsProceed = new(Blue: Lamp.Slow);

    /// <summary>Lets a train pass at stop, on sight (SŽ D1, article 138). An ETCS stop marker shows only the white light.</summary>
    public static SignalAspect CallOn(bool isMarker) => new(Red: isMarker ? Lamp.Off : Lamp.On, White: Lamp.Slow);

    /// <summary>The upper light. Speed 0 means no restriction at the next signal.</summary>
    public static SignalAspect Expecting(bool nextStops, int nextSpeed) => nextStops
        ? new(UpperYellow: Lamp.On)
        : nextSpeed switch
        {
            0 => new(Green: Lamp.On),
            40 => new(UpperYellow: Lamp.Slow),
            60 => new(UpperYellow: Lamp.Fast),
            80 => new(Green: Lamp.Slow),
            100 => new(Green: Lamp.Fast),
            _ => new(Green: Lamp.Fast, Expect120: true),
        };

    /// <summary>Adds the lower light for the speed through the switches ahead. 0 adds nothing.</summary>
    public SignalAspect WithSpeed(int speed) =>
        speed == 0 ? this : this with { LowerYellow = Lamp.On, Speed = speed };

    /// <summary>
    /// What a curve without cant allows in km/h. 0.65 m/s2 sideways, the usual comfort limit:
    /// 190 m gives 40 km/h, 760 m gives 80.
    /// </summary>
    public static float SwitchSpeed(float radius) => 2.91f * Mathf.Sqrt(radius);

    /// <summary>The fastest signalled speed for a switch leg of this radius, or 0 if it needs no restriction.</summary>
    public static int SpeedForRadius(float radius)
    {
        float speed = SwitchSpeed(radius);
        if (speed >= 160f)
            return 0;
        foreach (int signalled in SignalledSpeeds)
            if (speed >= signalled)
                return signalled;
        return SignalledSpeeds[^1];
    }

    /// <summary>The Czech name of the aspect, as in SŽ D1.</summary>
    public string Describe()
    {
        if (this == Dark)
            return "Zhaslé";
        if (White == Lamp.Slow)
            return "Přivolávací návěst";
        if (Red != Lamp.Off)
            return "Stůj";
        if (Blue == Lamp.On)
            return "Posun zakázán";
        if (Blue == Lamp.Slow)
            return "Jízda vlaku dovolena";
        if (this == ShuntingAllowed)
            return "Posun dovolen";

        string upper = (UpperYellow, Green) switch
        {
            (Lamp.On, _) => "Výstraha",
            (Lamp.Slow, _) => "Očekávejte rychlost 40 km/h",
            (Lamp.Fast, _) => "Očekávejte rychlost 60 km/h",
            (_, Lamp.Slow) => "Očekávejte rychlost 80 km/h",
            (_, Lamp.Fast) => $"Očekávejte rychlost {(Expect120 ? 120 : 100)} km/h",
            _ => "Volno",
        };
        if (White == Lamp.On)
            return Speed == 0 ? $"Opakování návěsti {upper}" : $"Rychlost {Speed} km/h a opakování návěsti {upper}";
        return Speed == 0 ? upper : $"Rychlost {Speed} km/h a {char.ToLowerInvariant(upper[0])}{upper[1..]}";
    }
}
