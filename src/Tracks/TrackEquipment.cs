namespace Slopsim.Tracks;

public enum Catenary { None, Dc3kV, Ac25kV }

public enum Sleepers { Concrete, Wood }

public enum TrackBed { Ballast, Slab }

/// <summary>What a segment is fitted with. Every combination is allowed.</summary>
public readonly record struct TrackEquipment(
    Catenary Catenary = Catenary.None,
    bool Etcs = false,
    Sleepers Sleepers = Sleepers.Concrete,
    TrackBed Bed = TrackBed.Ballast);
