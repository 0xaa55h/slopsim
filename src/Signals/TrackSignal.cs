namespace Slopsim.Signals;

public enum SignalType
{
    Entry,
    Exit,
    Route,
    Block,
    Distant,
    Repeater,
    Shunting,
    EtcsStop,
    EtcsBlock,
    EtcsLocation,
    /// <summary>Rychlostník: line speed from here on.</summary>
    SpeedBoard,
    /// <summary>Předvěstník: announces a lower line speed ahead.</summary>
    SpeedWarning,
}

/// <summary>
/// A signal or board on a joint, for trains heading to the joint's ahead side, or its other side.
/// <paramref name="Speed"/> is in km/h, for the section behind a signal or the line behind a
/// board; 0 leaves it to the switches. With <paramref name="IsHung"/> it is fixed to the catenary's
/// masts, if the track has any.
/// </summary>
public sealed record TrackSignal(int Id, int NodeId, bool Ahead, SignalType Type, int Speed = 0, bool IsHung = false)
{
    /// <summary>Speeds the lights can show (SŽ D1, article 113).</summary>
    public static readonly int[] LightSpeeds = [40, 60, 80, 100, 120];

    public static bool IsSpeedBoard(SignalType type) => type is SignalType.SpeedBoard or SignalType.SpeedWarning;

    /// <summary>Block signals only have single lights, so they cannot show a speed.</summary>
    public static bool CanShowSpeed(SignalType type) => type is SignalType.Entry or SignalType.Exit or SignalType.Route;

    /// <summary>Needs a route to clear.</summary>
    public bool IsControlled => Type is SignalType.Entry or SignalType.Exit or SignalType.Route or SignalType.EtcsStop;

    /// <summary>Clears by itself when the line ahead is free.</summary>
    public bool IsAutomatic => Type is SignalType.Block or SignalType.EtcsBlock;

    /// <summary>Can stop trains, so it bounds blocks and train routes.</summary>
    public bool IsMain => IsControlled || IsAutomatic;

    /// <summary>Ends a section of track, for both directions. Everything else merely stands beside it.</summary>
    public bool DividesTrack => IsMain || Type == SignalType.Shunting;

    /// <summary>A route may begin here.</summary>
    public bool CanStartRoute => IsControlled || Type == SignalType.Shunting;
}
