using System;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>Standing locomotives, without a scene.</summary>
public static class TrainTests
{
    private static bool HasCab(VehicleType type) => HasCab(type.Unit[0], false) && HasCab(type.Unit[^1], true);

    private static bool HasCab(VehicleType type, bool atRear)
    {
        var model = type.CreateModel();
        // It is looked out of outwards, from within the vehicle.
        bool hasCab = model.OpenCab(atRear) is { } cab && Mathf.Abs((cab.Transform * cab.Eye).Origin.Z) < type.Length / 2f && ((cab.Transform * cab.Eye).Basis.Z.Z > 0f) != atRear;
        model.Free();
        return hasCab;
    }

    private static readonly VehicleType[] Eso = [VehicleType.EsoOriginal];

    public static void Run(Action<bool, string> check)
    {
        var (network, control, fleet) = Line();
        TrackPosition On(float x) => network.Find(new Vector2(x, 0), 0.1f)!.Value;

        var eso = fleet.Place(On(50), true, Eso);
        var stance = fleet.StancesOf(eso)[0];
        check(Mathf.IsEqualApprox(stance.Front.DistanceTo(stance.Rear), 8.3f) && stance.Front.X > stance.Rear.X, "bogies stand 8.3 m apart, front first");
        check(fleet.FindProblem(On(66), Eso) != null && fleet.FindProblem(On(67), Eso) == null, "the next one fits buffer to buffer, 16.8 m on");
        check(fleet.FindProblem(On(5), Eso) != null, "none hangs over the end of the track");
        var turned = fleet.Place(On(120), false, Eso);
        check(fleet.StancesOf(turned)[0].Front.X < fleet.StancesOf(turned)[0].Rear.X, "it can face the other way");
        check(fleet.Find(new Vector2(57, 1))?.Id == eso.Id && fleet.Find(new Vector2(75, 0)) == null, "it is found by its outline");
        fleet.Remove(turned.Id);

        // Signals, and splitting the track right under the locomotive.
        var signal = network.PlaceSignal(network.AnchorAt(new Vector2(20, 0), 0.1f), 0f, SignalType.Block);
        check(fleet.Trains.Count == 1 && control.AspectOf(signal).Describe() == "Stůj", "a locomotive holds the signal behind it at stop");
        network.PlaceSignal(network.AnchorAt(new Vector2(52, 0), 0.1f), 0f, SignalType.Distant);
        var after = fleet.StancesOf(eso)[0];
        check(after.Front.DistanceTo(stance.Front) < 0.01f && eso.Way.Count == 2, "it stays put when its track is split");
        network.Undo();
        check(fleet.StancesOf(eso)[0].Front.DistanceTo(stance.Front) < 0.01f, "and when that is undone");
        fleet.Remove(eso.Id);
        check(control.AspectOf(signal).Describe() != "Stůj", "the signal clears once it is gone");

        // Around a curve.
        (network, control, fleet) = Line();
        var arc = network.Segments.Values.Single(s => !s.Curve.IsStraight);
        var bent = fleet.StancesOf(fleet.Place(new TrackPosition(arc.Id, 50f), true, Eso))[0];
        check(Mathf.Abs(Mathf.Wrap(bent.FrontHeading - bent.RearHeading, -Mathf.Pi, Mathf.Pi) - 8.3f / 200f) < 0.001f, "each bogie follows the curve");
        network.Remove(network.Segments.Keys.ToList());
        check(fleet.Trains.Count == 0, "without track there is no locomotive");

        // Switches.
        (network, control, fleet) = Line();
        var branch = new TrackCurve(new Vector2(100, 0), 0f, 80f, -1 / 200f);
        network.Build(network.AnchorAt(branch.Start, 0.1f), TrackAnchor.Free(branch.End), [branch], default);
        check(fleet.FindProblem(On(97), Eso) != null && fleet.FindProblem(On(85), Eso) == null, "none can be put across a switch");

        // Several vehicles.
        (network, control, fleet) = Line();
        var pair = fleet.Place(On(50), true, [VehicleType.EsoRegioJet, VehicleType.EsoCeskeDrahy]);
        var stances = fleet.StancesOf(pair);
        check(Mathf.IsEqualApprox(stances[0].Middle.X, 58.4f) && Mathf.IsEqualApprox(stances[1].Middle.X, 41.6f), "vehicles stand buffer to buffer, first one leading");
        check(fleet.Find(new Vector2(40, 0)) == pair && fleet.Find(new Vector2(60, 0)) == pair, "a train is found by any vehicle");
        check(VehicleType.All.All(v => v.PivotSpacing < v.Length && v.IsPowered == (v.Pull > 0f)), "every vehicle in the catalogue makes sense");
        check(VehicleType.Every.All(v => (v.Kind == VehicleKind.Railcar || v.IsPowered == (v.Kind is VehicleKind.Electric or VehicleKind.Diesel)) && (v.Kind == VehicleKind.Electric) == (v.Supplies.Count > 0)
            && v.IsPowered == (v.Purpose == "")), "electric ones know their voltages and wagons their purpose");
        check(VehicleType.Every.Select(v => v.Icon).Distinct().Count() == VehicleType.Every.Count, "and each has its own picture");
        check(VehicleType.PershingGreen.Specification.Contains("pod trolejí 3 kV\nNejvýš 120 km/h, výkon 3\u00a0480 kW, tah 285 kN\nDélka 16,8 m, hmotnost 85 t"),
            VehicleType.PershingGreen.Specification.Replace('\n', '|'));
        check(VehicleType.All.Where(v => v.IsPowered).All(HasCab), "and every locomotive and unit has a cab at both ends");
        check(VehicleType.All.All(v => !v.IsJoinedAhead && !v.Unit[^1].IsJoinedBehind && v.Unit.Zip(v.Unit.Skip(1)).All(p => new Car(0, p.First).IsJoinedTo(new Car(0, p.Second)))),
            "units are complete");
        check(VehicleType.RegionovaTrio.UnitSpecification.Contains("o 3 vozech") && VehicleType.RegionovaTrio.UnitSpecification.Contains("výkon 484 kW, tah 66 kN\nDélka 42,4 m, hmotnost 62,3 t"),
            VehicleType.RegionovaTrio.UnitSpecification.Replace('\n', '|'));
        var express = Line().Item3.Place(On(80), true, [VehicleType.Vectron, VehicleType.Bmpz, VehicleType.Bmpz]);
        check(Mathf.IsEqualApprox(express.Vehicles.Sum(v => v.Length), 71.98f) && express.Vehicles.Min(v => v.TopSpeed) == 230, "a ComfortJet train is made for 230 km/h");
        check(fleet.FindProblem(On(75), Eso) != null && fleet.FindProblem(On(76), Eso) == null, "its whole length is taken");
        check(fleet.FindProblem(On(150), []) != null, "an empty train cannot be placed");
    }

    /// <summary>A 200 m straight and an arc.</summary>
    private static (TrackNetwork, Interlocking, Fleet) Line()
    {
        var network = new TrackNetwork();
        var straight = new TrackCurve(Vector2.Zero, 0f, 200f, 0f);
        var arc = new TrackCurve(straight.End, 0f, 100f, 1 / 200f);
        network.Build(TrackAnchor.Free(Vector2.Zero), TrackAnchor.Free(arc.End), [straight, arc], default);
        var control = new Interlocking(network);
        return (network, control, new Fleet(control));
    }
}
