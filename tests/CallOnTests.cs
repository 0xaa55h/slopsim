using System;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;
using Station = Slopsim.Tests.SignalTests.Station;

namespace Slopsim.Tests;

/// <summary>Signals that call trains onto taken track (SŽ D1, article 138).</summary>
public static class CallOnTests
{
    private const float East = 0f;

    public static void Run(Action<bool, string> check)
    {
        ByHand(check);
        OnTrip(check);
        Onward(check);
    }

    private static void ByHand(Action<bool, string> check)
    {
        var s = new Station();
        var distant = s.Place(-990, 0, East, SignalType.Block);
        int taken = s.SegmentAt(0);
        s.Control.SetOccupied(taken, true);
        s.Control.SetOccupied(Loop(s).SegmentId, true);
        check(!s.Set(s.Entry, s.ExitMain).IsValid, "taken track refuses a normal route");
        var route = s.Control.SetRoute(s.Entry.Id, s.ExitMain.NodeId, true).Routes.Single();
        check(route.IsCallOn && s.Shows(s.Entry) == "Přivolávací návěst", $"but a train can be called on: {s.Shows(s.Entry)}");
        check(s.Control.AspectOf(s.Entry) is { Red: Lamp.On, White: Lamp.Slow, UpperYellow: Lamp.Off, LowerYellow: Lamp.Off }, "red stays, white flashes");
        check(!s.Control.MayPass(s.Entry) && s.Shows(distant).Contains("Výstraha"), $"the signal before still tells to expect stop: {s.Shows(distant)}");
        check(s.Control.SpeedOf(route) == 40, "40 km/h at most");
        s.Control.Cancel(route);
        check(s.Shows(s.Entry) == "Stůj", "without the route it is at stop again");

        s.Network.ChangeSignal(s.Entry.Id, SignalType.EtcsStop, 0);
        s.Control.SetRoute(s.Entry.Id, s.ExitMain.NodeId, true);
        check(s.Control.AspectOf(s.Network.Signals[s.Entry.Id]) is { White: Lamp.Slow, Blue: Lamp.Off, Red: Lamp.Off }, "an ETCS marker shows only the white light");

        s = new Station();
        check(!s.Control.SetRoute(s.Entry.Id, s.ExitMain.NodeId, true).Routes.Single().IsCallOn, "free track needs none, even if it is asked for");
        check(!s.Control.SetRoute(s.Entry.Id, s.ExitLoop.NodeId, true).IsValid, "a route that is set already is never crossed");
        s = new Station();
        s.Control.SetOccupied(s.SegmentAt(-500), true);
        check(!s.Control.SetRoute(s.Entry.Id, s.ExitMain.NodeId, true).IsValid, "nor vehicles before a switch");
    }

    private static void OnTrip(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var wagons = TripTests.Place(s, fleet, 100, true, TripTests.Wagon, TripTests.Wagon);
        fleet.Place(Loop(s), true, [TripTests.Wagon]);
        var train = TripTests.Place(s, fleet, -900, true);
        check(fleet.Send(train, Destination.Joint(s.ExitMain.NodeId)).IsValid, "a trip to taken track can be planned");
        TripTests.Wait(fleet, 90f, () => train.Speed == 0f && train.Driven > 100f);
        check(train.Trip?.Problem == "Kolej je obsazená" && s.Shows(s.Entry) == "Stůj" && fleet.MayCallOn(train), $"the train waits and may be called on: {train.Trip?.Problem}");
        TripTests.Wait(fleet, 10f, () => false);
        check(train.Speed == 0f && s.Shows(s.Entry) == "Stůj", "that never happens by itself");

        fleet.CallOn(train);
        float fastest = 0f;
        bool hasShown = false;
        bool isThere = TripTests.Wait(fleet, 200f, () => train.Trip == null, () =>
        {
            fastest = Mathf.Max(fastest, train.Speed);
            hasShown |= s.Shows(s.Entry) == "Přivolávací návěst";
        });
        check(isThere && hasShown && fastest * 3.6f is > 35f and < 40.1f, $"it goes on at no more than 40 km/h: {fastest * 3.6f:0.0}");
        float gap = fleet.StancesOf(wagons)[^1].Middle.X - TripTests.Wagon.Length / 2f - TripTests.Nose(fleet, train).X;
        check(gap is > 4f and < 6f && train.Notice == "Dojel ke stojícím vozům", $"and stops {gap:0.0} m before what stands there: {train.Notice}");
        check(s.Control.Routes.Count == 0 && !fleet.MayCallOn(train), "nothing stays locked");
        var coupling = fleet.PlanCoupling(train, wagons);
        check(coupling.IsValid && fleet.Send(train, coupling.Destination).IsValid
            && TripTests.Wait(fleet, 30f, () => train.Trip == null) && train.Cars.Count == 3, "then it can be coupled");
    }

    private static void Onward(Action<bool, string> check)
    {
        // Beyond the next main signal it goes as fast as ever.
        var s = new Station();
        var fleet = new Fleet(s.Control);
        int straight = s.SegmentAt(200);
        s.Control.MarkOccupied([straight], true);
        var train = TripTests.Place(s, fleet, -900, true);
        s.Control.SetOccupied(Loop(s).SegmentId, true);
        fleet.Send(train, Destination.Joint(s.Block2.NodeId));
        TripTests.Wait(fleet, 90f, () => train.Speed == 0f && train.Driven > 100f);
        fleet.CallOn(train);
        TripTests.Wait(fleet, 5f, () => false);
        s.Control.MarkOccupied([straight], false);
        float inside = 0f, beyond = 0f;
        check(TripTests.Wait(fleet, 300f, () => train.Trip == null, () =>
        {
            float at = TripTests.Nose(fleet, train).X;
            if (at is > -600 and < 250)
                inside = Mathf.Max(inside, train.Speed);
            else if (at > 300)
                beyond = Mathf.Max(beyond, train.Speed);
        }) && inside * 3.6f < 40.1f && beyond * 3.6f > 60f, $"on sight only up to the next main signal: {inside * 3.6f:0}, then {beyond * 3.6f:0} km/h");
    }

    /// <summary>On the track beside the main one, before its exit signal.</summary>
    private static TrackPosition Loop(Station s) =>
        s.Network.Find(s.Network.Nodes[s.ExitLoop.NodeId].Position + new Vector2(-60, 0), 25f)!.Value;
}
