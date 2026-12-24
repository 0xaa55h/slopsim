using System;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;
using Station = Slopsim.Tests.SignalTests.Station;
using static Slopsim.Tests.TripTests;

namespace Slopsim.Tests;

/// <summary>Trains that are divided and joined, without a scene.</summary>
public static class CouplingTests
{
    public static void Run(Action<bool, string> check)
    {
        Uncoupling(check);
        RunningAround(check);
        Orientation(check);
        BehindSignals(check);
        Refusals(check);
        Units(check);
    }

    private static Vector2[] MiddlesOf(Fleet fleet, params Train[] trains) =>
        trains.SelectMany(t => fleet.StancesOf(t)).Select(s => s.Middle).OrderBy(m => m.X).ToArray();

    private static bool IsSame(Vector2[] a, Vector2[] b, float margin = 0.02f) =>
        a.Length == b.Length && a.Zip(b).All(p => p.First.DistanceTo(p.Second) < margin);

    /// <summary>The numbers of all vehicles from west to east.</summary>
    private static int[] Order(Fleet fleet) => fleet.Trains.Values
        .SelectMany(t => fleet.StancesOf(t).Zip(t.Cars, (s, c) => (s.Middle.X, c.Id))).OrderBy(c => c.X).Select(c => c.Id).ToArray();

    /// <summary>Which way a vehicle faces on the map.</summary>
    private static float FacingOf(Fleet fleet, int car)
    {
        var train = fleet.Trains.Values.First(t => t.Cars.Any(c => c.Id == car));
        int i = train.Cars.Select(c => c.Id).ToList().IndexOf(car);
        var stance = train.Cars[i].IsTurned ? fleet.StancesOf(train)[i].Turned : fleet.StancesOf(train)[i];
        return Mathf.Sign(stance.Front.X - stance.Rear.X);
    }

    private static void Uncoupling(Action<bool, string> check)
    {
        foreach (bool east in new[] { true, false })
        {
            var s = new Station();
            var fleet = new Fleet(s.Control);
            var train = Place(s, fleet, 0, east, Eso, Wagon, Wagon);
            var before = MiddlesOf(fleet, train);
            var wagons = fleet.Uncouple(train, 1);
            check(train.IsPowered && train.Cars.Count == 1 && wagons is { IsPowered: false, Cars.Count: 2 } && fleet.Trains.Count == 2,
                "the locomotive leaves its wagons and stays the train it was");
            check(IsSame(before, MiddlesOf(fleet, train, wagons)), "nothing moves when uncoupled");
            var last = fleet.Uncouple(wagons, 1);
            check(IsSame(before, MiddlesOf(fleet, train, wagons, last)), "wagons can be parted too");
            fleet.Send(train, Destination.OnTrack(s.Network, s.Network.Find(new Vector2(east ? 200 : -200, 0), 1f)!.Value));
            check(Wait(fleet, 200f, () => train.Trip == null) && train.Notice == "V cíli", "the locomotive goes on alone");
            check(IsSame(east ? before[..2] : before[1..], MiddlesOf(fleet, wagons, last)), "and the wagons stay");
        }

        var line = new Station();
        var pushing = new Fleet(line.Control);
        var long1 = Place(line, pushing, 0, true, Wagon, Wagon, Eso);
        pushing.Send(long1, Destination.OnTrack(line.Network, line.Network.Find(new Vector2(-200, 0), 1f)!.Value));
        Wait(pushing, 200f, () => long1.Trip == null);
        var reversed = MiddlesOf(pushing, long1);
        var rest = pushing.Uncouple(long1, 2);
        check(long1.IsReversed && long1.Vehicles[0] == Eso && IsSame(reversed, MiddlesOf(pushing, long1, rest)), "a train that went backwards is divided in place as well");
    }

    private static void RunningAround(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, 0, true, Eso, Wagon, Wagon);
        int loco = train.Cars[0].Id;
        var wagons = fleet.Uncouple(train, 1);
        var stood = MiddlesOf(fleet, wagons);
        bool Go(Destination destination)
        {
            var plan = fleet.Send(train, destination);
            return plan.IsValid && Wait(fleet, 400f, () => train.Trip == null);
        }
        check(Go(Destination.OnTrack(s.Network, s.Network.Find(new Vector2(500, 0), 1f)!.Value)), "the locomotive leaves the station");
        check(Go(Destination.OnTrack(s.Network, s.Network.Find(new Vector2(-500, 0), 1f)!.Value)) && Nose(fleet, train).X < -490,
            $"runs around its wagons on the other track ({train.Notice})");
        check(IsSame(stood, MiddlesOf(fleet, wagons)), "without touching them");
        var plan = fleet.PlanCoupling(train, wagons);
        check(plan is { IsValid: true, Reverses: true } && plan.Length > 400f, $"the way back to them is found ({plan.Problem} {plan.Length:0} m)");
        fleet.Send(train, plan.Destination);
        float fastest = 0f;
        check(Wait(fleet, 400f, () => fleet.Trains.Count == 1, () => fastest = Nose(fleet, train).X > -60f && train.Speed > 0f ? Mathf.Max(fastest, train.Speed * 3.6f) : fastest),
            $"it drives up to them and couples ({train.Notice})");
        check(fastest is > 1f and < 41f, $"slowly ({fastest:0} km/h)");
        check(train is { Notice: "Zapřaženo", Trip: null, Cars.Count: 3, Speed: 0f } && s.Control.Routes.Count == 0, "then they are one train, and no route stays set");
        check(IsSame(stood, MiddlesOf(fleet, train)[1..], 0.1f) && Order(fleet)[0] == loco, "with the locomotive at the other end");
        check(Go(Destination.OnTrack(s.Network, s.Network.Find(new Vector2(-800, 0), 1f)!.Value)) && Order(fleet)[0] == loco
            && MiddlesOf(fleet, train) is var gone && gone[^1].X - gone[0].X is > 40f and < 50f, $"and it pulls them away ({train.Notice})");
    }

    private static void Orientation(Action<bool, string> check)
    {
        // Every way two trains can face each other.
        foreach (bool east in new[] { true, false })
            foreach (bool otherEast in new[] { true, false })
                foreach (float x in new[] { -100f, 100f })
                {
                    var s = new Station();
                    var fleet = new Fleet(s.Control);
                    var train = Place(s, fleet, x, east, Eso, Wagon);
                    var other = Place(s, fleet, 0, otherEast, Wagon, Eso);
                    var (order, facing) = (Order(fleet), train.Cars.Concat(other.Cars).ToDictionary(c => c.Id, c => FacingOf(fleet, c.Id)));
                    var plan = fleet.PlanCoupling(train, other);
                    fleet.Send(train, plan.Destination);
                    bool isJoined = Wait(fleet, 200f, () => fleet.Trains.Count == 1);
                    var xs = MiddlesOf(fleet, train);
                    float ends = (train.Vehicles[0].Length + train.Vehicles[^1].Length) / 2f;
                    check(isJoined && Order(fleet).SequenceEqual(order) && facing.All(f => FacingOf(fleet, f.Key) == f.Value)
                        && Mathf.Abs(xs[^1].X - xs[0].X - (train.Length - ends)) < 0.2f,
                        $"joined in order, all facing as before (east {east}, {otherEast}, from {x})");
                    var parted = fleet.Uncouple(train, 2);
                    check(IsSame(xs, MiddlesOf(fleet, train, parted)) && facing.All(f => FacingOf(fleet, f.Key) == f.Value), "and parted again");
                }
    }

    /// <summary>Cars of a unit stay together, whichever way it faces.</summary>
    private static void Units(Action<bool, string> check)
    {
        foreach (bool isAhead in new[] { true, false })
        {
            var s = new Station();
            var fleet = new Fleet(s.Control);
            var unit = Place(s, fleet, 0, isAhead, [.. VehicleType.RegionovaTrio.Unit]);
            var railcar = Place(s, fleet, -150, true, VehicleType.Orchestrion, VehicleType.Trailer010);
            fleet.Send(railcar, fleet.PlanCoupling(railcar, unit).Destination);
            check(Wait(fleet, 200f, () => fleet.Trains.Count == 1) && railcar.Cars.Count == 5, "a railcar fetches a unit");
            var joined = railcar.Cars.Zip(railcar.Cars.Skip(1), (a, b) => a.IsJoinedTo(b)).ToArray();
            check(joined.Count(j => j) == 2 && joined[Array.IndexOf(joined, true) + 1], $"whose cars are still joined ({string.Join(",", joined)})");
            foreach (int i in Enumerable.Range(1, 4).Where(i => joined[i - 1]))
            {
                bool isRefused = false;
                try
                {
                    fleet.Uncouple(railcar, i);
                }
                catch (InvalidOperationException)
                {
                    isRefused = true;
                }
                check(isRefused && railcar.Cars.Count == 5, "it cannot be divided inside");
            }
            var rest = fleet.Uncouple(railcar, Array.IndexOf(joined, false, 1) is var at && at > 0 && joined[0] ? 3 : 2);
            check(new[] { rest, railcar }.Any(t => t.Cars.Count == 3 && t.IsPowered && t.Vehicles.All(v => v.Kind == VehicleKind.Railcar)), "but it can be left as a whole");
        }
    }

    private static void BehindSignals(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var wagons = Place(s, fleet, 0, true, Wagon, Wagon);
        var train = Place(s, fleet, -900, true);
        check(fleet.Send(train, fleet.PlanCoupling(train, wagons).Destination).IsValid && Wait(fleet, 400f, () => fleet.Trains.Count == 1),
            $"wagons beyond a main signal are reached ({train.Trip?.Problem ?? train.Notice})");
        check(train.Cars.Count == 3 && s.Shows(s.Entry) == "Stůj", "and the signal is at stop behind the train");

        (s, fleet) = (new Station(), null!);
        fleet = new Fleet(s.Control);
        wagons = Place(s, fleet, 850, true, Wagon);
        train = Place(s, fleet, 500, true);
        fleet.Send(train, fleet.PlanCoupling(train, wagons).Destination);
        check(Wait(fleet, 400f, () => fleet.Trains.Count == 1), $"so are those beyond a block signal ({train.Trip?.Problem ?? train.Notice})");
    }

    private static void Refusals(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var wagons = Place(s, fleet, 0, true, Wagon, Wagon);
        var train = Place(s, fleet, -200, true);
        check(!fleet.PlanCoupling(wagons, train).IsValid && !fleet.PlanCoupling(train, train).IsValid, "wagons fetch nothing, and no train fetches itself");
        check(Fleet.FindUncouplingProblem(train) != null && Fleet.FindUncouplingProblem(wagons) == null, "a single vehicle cannot be divided");
        fleet.Send(train, fleet.PlanCoupling(train, wagons).Destination);
        Wait(fleet, 5f, () => false);
        check(Fleet.FindUncouplingProblem(train) != null, "nor can a moving train");
        fleet.Remove(wagons.Id);
        check(Wait(fleet, 60f, () => train.Trip == null) && train.Notice == "Vozy už tam nestojí", "a train stops if what it was sent for is gone");
        var full = Place(s, fleet, 900, true, Enumerable.Repeat(Wagon, 16).ToArray());
        check(!fleet.PlanCoupling(train, full).IsValid, "trains do not get longer than allowed");
    }
}
