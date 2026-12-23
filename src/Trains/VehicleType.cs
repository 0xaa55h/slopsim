using System;
using System.Collections.Generic;
using Godot;

namespace Slopsim.Trains;

/// <summary>Where the bogies of a vehicle stand, facing the way it faces, and the segment under its middle.</summary>
public sealed record Stance(Vector2 Front, float FrontHeading, Vector2 Rear, float RearHeading, int SegmentId)
{
    public Vector2 Middle => (Front + Rear) / 2f;
    /// <summary>The same place for a vehicle that faces the other way.</summary>
    public Stance Turned => new(Rear, RearHeading + Mathf.Pi, Front, FrontHeading + Mathf.Pi, SegmentId);
}

/// <summary>
/// A locomotive or wagon the planner offers. Lengths are in metres over buffers and between bogie
/// pivots, the speed in km/h, mass in tonnes, power in kW and pull in kN; wagons have neither.
/// The sound is a recording for <see cref="TrainSound"/>.
/// </summary>
public sealed record VehicleType(
    string Name, string Icon, float Length, float PivotSpacing, int TopSpeed, float Mass, float Power, float Pull,
    Func<VehicleModel> CreateModel, string? Sound = null)
{
    public bool IsPowered => Power > 0f;

    /// <summary>The first part of the name, without the livery.</summary>
    public string Class => Name.Split(',')[0];

    /// <summary>Pixels per metre in the pictures, and metres they are high from the rail top.</summary>
    public const float PicturePixels = 16f;
    public const float PictureHeight = 5f;

    /// <summary>The vehicle from its left side, or from its right one if it is turned, so that the train's first vehicle is on the left.</summary>
    public Texture2D PictureOf(bool isTurned) => GD.Load<Texture2D>($"res://icons/vehicles/{Icon}_{(isTurned ? "right" : "left")}.png");

    public static readonly VehicleType EsoOriginal = Eso("362 „Eso“, původní modro-žlutý nátěr", "362_original", Livery.Original);
    public static readonly VehicleType EsoCeskeDrahy = Eso("362 „Eso“, České dráhy", "362_cd", Livery.CeskeDrahy);
    public static readonly VehicleType EsoRegioJet = Eso("362 „Eso“, RegioJet", "362_regiojet", Livery.RegioJet);

    public static readonly VehicleType BrejlovecCeskeDrahy = Brejlovec("754 „Brejlovec“, České dráhy", "754_cd", Livery754.CeskeDrahy);
    public static readonly VehicleType BrejlovecWhiteCabs = Brejlovec("754 „Brejlovec“, bílé čelo", "754_white", Livery754.WhiteCabs);

    public static readonly VehicleType Bpee = new(
        "Bpee237, vůz 2. třídy, České dráhy", "bpee_cd", CoachModel.Length, CoachModel.PivotSpacing, 160, 43f, 0f, 0f, () => new CoachModel());

    public static readonly VehicleType Vectron = new(
        "384 „Vectron“, České dráhy", "384_cd", VectronModel.Length, VectronModel.PivotSpacing, 230, 90f, 6400f, 320f, () => new VectronModel());

    public static readonly VehicleType Bmpz = new(
        "Bmpz885, vůz 2. třídy ComfortJet, České dráhy", "bmpz_cd", ComfortJetModel.Length, ComfortJetModel.PivotSpacing, 230, 49.5f, 0f, 0f,
        () => new ComfortJetModel());

    /// <summary>Everything the player can put in a train. A new vehicle only has to be added here.</summary>
    public static readonly IReadOnlyList<VehicleType> All =
        [EsoOriginal, EsoCeskeDrahy, EsoRegioJet, BrejlovecCeskeDrahy, BrejlovecWhiteCabs, Bpee, Vectron, Bmpz];

    private static VehicleType Eso(string name, string icon, Livery livery) => new(
        name, icon, Class362Model.Length, Class362Model.PivotSpacing, 140, 87f, 3060f, 258f, () => new Class362Model(livery),
        "res://sounds/eso_362.wav");

    private static VehicleType Brejlovec(string name, string icon, Livery754 livery) => new(
        name, icon, Class754Model.Length, Class754Model.PivotSpacing, 100, 74.4f, 1325f, 215f, () => new Class754Model(livery));
}
