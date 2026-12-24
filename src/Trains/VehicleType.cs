using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>Where the bogies of a vehicle stand, facing the way it faces, and the segment under its middle.</summary>
public sealed record Stance(Vector2 Front, float FrontHeading, Vector2 Rear, float RearHeading, int SegmentId)
{
    public Vector2 Middle => (Front + Rear) / 2f;
    /// <summary>The same place for a vehicle that faces the other way.</summary>
    public Stance Turned => new(Rear, RearHeading + Mathf.Pi, Front, FrontHeading + Mathf.Pi, SegmentId);
}

public enum VehicleKind { Electric, Diesel, Railcar, Passenger, Freight }

/// <summary>
/// A locomotive, railcar or wagon the planner offers: a class in one of its liveries. Lengths are in metres
/// over buffers and between bogie pivots, the speed in km/h, mass in tonnes, power in kW and pull
/// in kN; wagons have neither. The sound is a recording for <see cref="TrainSound"/>.
/// </summary>
public sealed record VehicleType(
    string Class, string Livery, VehicleKind Kind, string Icon, float Length, float PivotSpacing, int TopSpeed, float Mass, float Power, float Pull,
    Func<VehicleModel> CreateModel, string? Sound = null)
{
    public string Name => $"{Class}, {Livery}";
    public bool IsPowered => Power > 0f;

    /// <summary>What an electric locomotive can draw its current from. Empty for all other vehicles.</summary>
    public IReadOnlyList<Catenary> Supplies { get; init; } = [];

    /// <summary>What a wagon is for.</summary>
    public string Purpose { get; init; } = "";

    /// <summary>Whether its engines work under this wire, or without one.</summary>
    public bool WorksUnder(Catenary catenary) => IsPowered && (Supplies.Count == 0 || Supplies.Contains(catenary));

    /// <summary>Whether the next car of a fixed unit belongs at its front or rear end. Such cars are never uncoupled.</summary>
    public bool IsJoinedAhead { get; init; }
    public bool IsJoinedBehind { get; init; }

    /// <summary>The cars behind this one, if it is the first of a unit. They are put in a train together.</summary>
    public IReadOnlyList<VehicleType> Trailing { get; init; } = [];

    /// <summary>What one gets by choosing it: the vehicle alone, or all cars of its unit.</summary>
    public IReadOnlyList<VehicleType> Unit => [this, .. Trailing];

    /// <summary>What it is and can do, in three lines.</summary>
    public string Specification => Describe([this]);

    /// <summary>The same for the whole unit.</summary>
    public string UnitSpecification => Describe(Unit);

    private string Describe(IReadOnlyList<VehicleType> cars)
    {
        static string Number(float number, string format) => number.ToString(format, CultureInfo.InvariantCulture).Replace(',', '\u00a0').Replace('.', ',');
        string kind = Kind switch
        {
            VehicleKind.Electric => $"Elektrická lokomotiva, jezdí jen pod trolejí {string.Join(" a ", Supplies.Select(s => s.Voltage()))}",
            VehicleKind.Diesel => "Dieselová lokomotiva, trolej nepotřebuje",
            VehicleKind.Railcar when cars.Count > 1 => $"Motorová jednotka o {cars.Count} vozech, trolej nepotřebuje",
            VehicleKind.Railcar when IsPowered => "Motorový vůz, trolej nepotřebuje",
            _ => Purpose,
        };
        string engine = IsPowered ? $", výkon {Number(cars.Sum(c => c.Power), "#,0")} kW, tah {Number(cars.Sum(c => c.Pull), "0")} kN" : "";
        return $"{kind}\nNejvýš {cars.Min(c => c.TopSpeed)} km/h{engine}\nDélka {Number(cars.Sum(c => c.Length), "0.0")} m, hmotnost {Number(cars.Sum(c => c.Mass), "0.#")} t";
    }

    /// <summary>Pixels per metre in the pictures, and metres they are high from the rail top.</summary>
    public const float PicturePixels = 16f;
    public const float PictureHeight = 5f;

    /// <summary>The vehicle from its left side, or from its right one if it is turned, so that the train's first vehicle is on the left.</summary>
    public Texture2D PictureOf(bool isTurned) => GD.Load<Texture2D>($"res://icons/vehicles/{Icon}_{(isTurned ? "right" : "left")}.png");

    private const string Corporate = "České dráhy";

    public static readonly VehicleType EsoOriginal = Eso("Původní modro-žlutý", "362_original", Trains.Livery.Original);
    public static readonly VehicleType EsoCeskeDrahy = Eso(Corporate, "362_cd", Trains.Livery.CeskeDrahy);
    public static readonly VehicleType EsoRegioJet = Eso("RegioJet", "362_regiojet", Trains.Livery.RegioJet);

    public static readonly VehicleType PershingGreen = Pershing("Zeleno-krémový", "163_green", Trains.Livery.PershingGreen);
    public static readonly VehicleType PershingCeskeDrahy = Pershing(Corporate, "163_cd", Trains.Livery.PershingCeskeDrahy);

    public static readonly VehicleType Vectron = Siemens(Corporate, "384_cd", VectronLivery.CeskeDrahy);
    public static readonly VehicleType VectronCities = Siemens("ČD, čtyři města", "193_cd", VectronLivery.Cities);
    public static readonly VehicleType VectronDb = Siemens("DB Schenker", "193_db", VectronLivery.DbSchenker);

    public static readonly VehicleType BrejlovecCeskeDrahy = Brejlovec(Corporate, "754_cd", Livery754.CeskeDrahy);
    public static readonly VehicleType BrejlovecWhiteCabs = Brejlovec("Bílé čelo", "754_white", Livery754.WhiteCabs);

    public static readonly VehicleType Kocour = new(
        "742 „Kocour“", "Červeno-žlutý", VehicleKind.Diesel, "742_red", Class742Model.Length, Class742Model.PivotSpacing, 90, 64f, 883f, 192f, () => new Class742Model());

    // The pull is that of the original; the frame, bogies and weight are kept.
    public static readonly VehicleType KocourRebuilt = new(
        "742.7 „Kocour“", "ČD Cargo", VehicleKind.Diesel, "7427_cdc", Class742Model.Length, Class742Model.PivotSpacing, 100, 64f, 1000f, 192f,
        () => new Class742RebuiltModel());

    public static readonly VehicleType Zehlicka111 = new(
        "111 „Žehlička“", "ČD Cargo", VehicleKind.Electric, "111_cdc", Class210Model.Length, Class210Model.PivotSpacing, 80, 70.4f, 872f, 188f,
        () => new Class210Model(Livery210.Cargo111)) { Supplies = [Catenary.Dc3kV] };
    public static readonly VehicleType Zehlicka210 = Zehlicka("ČD Cargo", "210_cdc", Livery210.Cargo);
    public static readonly VehicleType Zehlicka210Red = Zehlicka("Červený ČSD", "210_red", Livery210.Red);

    public static readonly VehicleType Bpee = new(
        "Bpee237", Corporate, VehicleKind.Passenger, "bpee_cd", CoachModel.Length, CoachModel.PivotSpacing, 160, 43f, 0f, 0f, () => new CoachModel())
        { Purpose = "Vůz 2. třídy, 78 míst k sezení" };

    public static readonly VehicleType Bmpz = new(
        "Bmpz885 ComfortJet", Corporate, VehicleKind.Passenger, "bmpz_cd", ComfortJetModel.Length, ComfortJetModel.PivotSpacing, 230, 49.5f, 0f, 0f,
        () => new ComfortJetModel()) { Purpose = "Vůz 2. třídy, 80 míst k sezení" };

    public static readonly VehicleType OpenWagon = new(
        "Eas-u", "ČD Cargo", VehicleKind.Freight, "eas_cdc", OpenWagonModel.Length, FreightParts.PivotSpacing, 120, 21.96f, 0f, 0f, () => new OpenWagonModel())
        { Purpose = "Otevřený vysokostěnný vůz na uhlí, šrot, dřevo a jiný sypký náklad, 72 m³" };

    public static readonly VehicleType FlatWagon = new(
        "Rmms", "ELZEL", VehicleKind.Freight, "rmms_elzel", FlatWagonModel.Length, FreightParts.PivotSpacing, 120, 20.26f, 0f, 0f, () => new FlatWagonModel())
        { Purpose = "Plošinový vůz se sklopnými klanicemi na trubky, kmeny, ocel a stroje" };

    public static readonly VehicleType Orchestrion = new(
        "810 „Orchestrion“", "Červeno-krémový", VehicleKind.Railcar, "810_cd", Class810Model.Length, RailcarShell.AxleSpacing, 80, 20f, 155f, 29f, () => new Class810Model(false));

    public static readonly VehicleType Trailer010 = new(
        "010", "Červeno-krémový", VehicleKind.Passenger, "010_cd", Class810Model.Length, RailcarShell.AxleSpacing, 80, 15f, 0f, 0f, () => new Class810Model(true))
        { Purpose = "Lehký přípojný vůz 2. třídy na lokálky, za motorový vůz 810" };

    // Only the mass of whole units is published. The pull is what one driven axle can put on the rail.
    private static readonly VehicleType Control914 = Regionova("914 „Regionova“", "914_cd", RegionovaCar.Control, 18f) with
        { IsJoinedAhead = true, Purpose = "Řídicí vůz jednotky 814/914 s nízkou podlahou" };
    public static readonly VehicleType Regionova814 = Regionova("814/914 „Regionova“", "814_cd", RegionovaCar.Motor, 21.6f) with
        { IsJoinedBehind = true, Trailing = [Control914] };

    private static readonly VehicleType TrioMiddle = Regionova("014 „Regionova Trio“", "014_cd", RegionovaCar.TrioMiddle, 18.1f) with
        { IsJoinedAhead = true, IsJoinedBehind = true, Purpose = "Vložený vůz jednotky Regionova Trio s nízkou podlahou" };
    private static readonly VehicleType TrioRear = Regionova("814.2 „Regionova Trio“", "8142_rear_cd", RegionovaCar.TrioRear, 22.1f) with { IsJoinedAhead = true };
    public static readonly VehicleType RegionovaTrio = Regionova("814.2 „Regionova Trio“", "8142_cd", RegionovaCar.TrioFront, 22.1f) with
        { IsJoinedBehind = true, Trailing = [TrioMiddle, TrioRear] };

    /// <summary>
    /// Everything the player can put in a train. A new vehicle only has to be added here; the planner
    /// groups them by kind and class.
    /// </summary>
    public static readonly IReadOnlyList<VehicleType> All =
    [
        EsoOriginal, EsoCeskeDrahy, EsoRegioJet, PershingCeskeDrahy, PershingGreen, Vectron, VectronCities, VectronDb,
        Zehlicka111, Zehlicka210, Zehlicka210Red, BrejlovecCeskeDrahy, BrejlovecWhiteCabs, Kocour, KocourRebuilt,
        Orchestrion, Regionova814, RegionovaTrio, Bpee, Bmpz, Trailer010, OpenWagon, FlatWagon,
    ];

    /// <summary>Every vehicle there is, also those that only come in a unit.</summary>
    public static readonly IReadOnlyList<VehicleType> Every = All.SelectMany(v => v.Unit).ToList();

    private static VehicleType Eso(string livery, string icon, Livery paint) => new(
        "362 „Eso“", livery, VehicleKind.Electric, icon, Class362Model.Length, Class362Model.PivotSpacing, 140, 87f, 3060f, 258f,
        () => new Class362Model(paint), "res://sounds/eso_362.wav") { Supplies = [Catenary.Dc3kV, Catenary.Ac25kV] };

    // The same body and bogies as class 362, without the part for 25 kV.
    private static VehicleType Pershing(string livery, string icon, Livery paint) => new(
        "163 „Peršing“", livery, VehicleKind.Electric, icon, Class362Model.Length, Class362Model.PivotSpacing, 120, 85f, 3480f, 285f,
        () => new Class362Model(paint), "res://sounds/eso_362.wav") { Supplies = [Catenary.Dc3kV] };

    // All liveries are sold as the same locomotive, although the real red one takes only 3 kV.
    private static VehicleType Siemens(string livery, string icon, VectronLivery paint) => new(
        "384 „Vectron“", livery, VehicleKind.Electric, icon, VectronModel.Length, VectronModel.PivotSpacing, 230, 90f, 6400f, 320f,
        () => new VectronModel(paint)) { Supplies = [Catenary.Dc3kV, Catenary.Ac25kV] };

    private static VehicleType Zehlicka(string livery, string icon, Livery210 paint) => new(
        "210 „Žehlička“", livery, VehicleKind.Electric, icon, Class210Model.Length, Class210Model.PivotSpacing, 80, 72f, 880f, 164f,
        () => new Class210Model(paint)) { Supplies = [Catenary.Ac25kV] };

    private static VehicleType Regionova(string name, string icon, RegionovaCar car, float mass)
    {
        bool isDriven = car is not (RegionovaCar.Control or RegionovaCar.TrioMiddle);
        return new(name, "Žluto-zelený", VehicleKind.Railcar, icon, car == RegionovaCar.TrioMiddle ? RegionovaModel.MiddleLength : RegionovaModel.EndLength,
            RailcarShell.AxleSpacing, 80, mass, isDriven ? 242f : 0f, isDriven ? 33f : 0f, () => new RegionovaModel(car));
    }

    private static VehicleType Brejlovec(string livery, string icon, Livery754 paint) => new(
        "754 „Brejlovec“", livery, VehicleKind.Diesel, icon, Class754Model.Length, Class754Model.PivotSpacing, 100, 74.4f, 1325f, 215f,
        () => new Class754Model(paint));
}
