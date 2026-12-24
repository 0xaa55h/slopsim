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

public enum VehicleKind { Electric, Diesel, Passenger, Freight }

/// <summary>
/// A locomotive or wagon the planner offers: a class in one of its liveries. Lengths are in metres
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

    /// <summary>What it is and can do, in three lines.</summary>
    public string Specification
    {
        get
        {
            static string Number(float number, string format) => number.ToString(format, CultureInfo.InvariantCulture).Replace(',', '\u00a0').Replace('.', ',');
            string kind = Kind switch
            {
                VehicleKind.Electric => $"Elektrická lokomotiva, jezdí jen pod trolejí {string.Join(" a ", Supplies.Select(s => s.Voltage()))}",
                VehicleKind.Diesel => "Dieselová lokomotiva, trolej nepotřebuje",
                _ => Purpose,
            };
            string engine = IsPowered ? $", výkon {Number(Power, "#,0")} kW, tah {Number(Pull, "0")} kN" : "";
            return $"{kind}\nNejvýš {TopSpeed} km/h{engine}\nDélka {Number(Length, "0.0")} m, hmotnost {Number(Mass, "0.#")} t";
        }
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

    public static readonly VehicleType Vectron = new(
        "384 „Vectron“", Corporate, VehicleKind.Electric, "384_cd", VectronModel.Length, VectronModel.PivotSpacing, 230, 90f, 6400f, 320f,
        () => new VectronModel()) { Supplies = [Catenary.Dc3kV, Catenary.Ac25kV] };

    public static readonly VehicleType BrejlovecCeskeDrahy = Brejlovec(Corporate, "754_cd", Livery754.CeskeDrahy);
    public static readonly VehicleType BrejlovecWhiteCabs = Brejlovec("Bílé čelo", "754_white", Livery754.WhiteCabs);

    public static readonly VehicleType Bpee = new(
        "Bpee237", Corporate, VehicleKind.Passenger, "bpee_cd", CoachModel.Length, CoachModel.PivotSpacing, 160, 43f, 0f, 0f, () => new CoachModel())
        { Purpose = "Vůz 2. třídy, 78 míst k sezení" };

    public static readonly VehicleType Bmpz = new(
        "Bmpz885 ComfortJet", Corporate, VehicleKind.Passenger, "bmpz_cd", ComfortJetModel.Length, ComfortJetModel.PivotSpacing, 230, 49.5f, 0f, 0f,
        () => new ComfortJetModel()) { Purpose = "Vůz 2. třídy, 80 míst k sezení" };

    /// <summary>
    /// Everything the player can put in a train. A new vehicle only has to be added here; the planner
    /// groups them by kind and class.
    /// </summary>
    public static readonly IReadOnlyList<VehicleType> All =
    [
        EsoOriginal, EsoCeskeDrahy, EsoRegioJet, PershingCeskeDrahy, PershingGreen, Vectron, BrejlovecCeskeDrahy, BrejlovecWhiteCabs, Bpee, Bmpz,
    ];

    private static VehicleType Eso(string livery, string icon, Livery paint) => new(
        "362 „Eso“", livery, VehicleKind.Electric, icon, Class362Model.Length, Class362Model.PivotSpacing, 140, 87f, 3060f, 258f,
        () => new Class362Model(paint), "res://sounds/eso_362.wav") { Supplies = [Catenary.Dc3kV, Catenary.Ac25kV] };

    // The same body and bogies as class 362, without the part for 25 kV.
    private static VehicleType Pershing(string livery, string icon, Livery paint) => new(
        "163 „Peršing“", livery, VehicleKind.Electric, icon, Class362Model.Length, Class362Model.PivotSpacing, 120, 85f, 3480f, 285f,
        () => new Class362Model(paint), "res://sounds/eso_362.wav") { Supplies = [Catenary.Dc3kV] };

    private static VehicleType Brejlovec(string livery, string icon, Livery754 paint) => new(
        "754 „Brejlovec“", livery, VehicleKind.Diesel, icon, Class754Model.Length, Class754Model.PivotSpacing, 100, 74.4f, 1325f, 215f,
        () => new Class754Model(paint));
}
