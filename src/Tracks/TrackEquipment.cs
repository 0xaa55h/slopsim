namespace Slopsim.Tracks;

public enum Catenary
{
    None,
    Dc3kV,
    Ac25kV,
    /// <summary>A wire without voltage that keeps two systems apart. Trains coast under it with pantographs down.</summary>
    Neutral,
}

public static class CatenaryNames
{
    public static string Voltage(this Catenary catenary) => catenary switch
    {
        Catenary.Dc3kV => "3 kV", Catenary.Ac25kV => "25 kV", Catenary.Neutral => "neutrální úsek", _ => "bez napětí",
    };

    public static bool IsLive(this Catenary catenary) => catenary is Catenary.Dc3kV or Catenary.Ac25kV;
}

public enum Sleepers { Concrete, Wood }

public enum TrackBed { Ballast, Slab }

/// <summary>What a segment is fitted with. Every combination is allowed.</summary>
public readonly record struct TrackEquipment(
    Catenary Catenary = Catenary.None,
    bool Etcs = false,
    Sleepers Sleepers = Sleepers.Concrete,
    TrackBed Bed = TrackBed.Ballast);
