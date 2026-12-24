using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;
using Station = Slopsim.Tests.SignalTests.Station;

namespace Slopsim.Tests;

/// <summary>Trains that drive to a destination, without a scene.</summary>
public static class TripTests
{
    private const float East = 0f;
    private const float West = Mathf.Pi;
    private const float Tick = 1 / 30f;

    // Most of these tracks have no wire, as that matters only to PowerTests.
    internal static readonly VehicleType Eso = VehicleType.EsoOriginal with { Supplies = [] };
    internal static readonly VehicleType Wagon = VehicleType.Bpee with { TopSpeed = 120 };

    public static void Run(Action<bool, string> check)
    {
        ToSignal(check);
        Speeds(check);
        Detours(check);
        Following(check);
        Opposing(check);
        Reversing(check);
        Stopping(check);
        EditedTrack(check);
        WithoutSignals(check);
        Anywhere(check);
        AtPlatforms(check);
        PastSwitches(check);
        Protecting(check);
        PastShuntingSignals(check);
        CouplingTests.Run(check);
        PowerTests.Run(check);
        CallOnTests.Run(check);
    }

    internal static Train Place(Station s, Fleet fleet, float x, bool east, params VehicleType[] vehicles)
    {
        var place = s.Network.Find(new Vector2(x, 0), 1f)!.Value;
        bool along = Mathf.Cos(s.Network.Segments[place.SegmentId].Curve.HeadingAt(place.Distance)) > 0f;
        return fleet.Place(place, along == east, vehicles.Length == 0 ? [Eso] : vehicles);
    }

    private static int NodeAt(Station s, float x) =>
        s.Network.Nodes.Values.MinBy(n => n.Position.DistanceTo(new Vector2(x, 0)))!.Id;

    /// <summary>The leading end.</summary>
    internal static Vector2 Nose(Fleet fleet, Train train)
    {
        var (stance, type) = train.IsReversed
            ? (fleet.StancesOf(train)[^1], train.Vehicles[^1]) : (fleet.StancesOf(train)[0], train.Vehicles[0]);
        var ahead = (stance.Front - stance.Rear).Normalized() * (train.IsReversed ? -1f : 1f);
        return stance.Middle + ahead * type.Length / 2f;
    }

    /// <summary>Lets time pass until the condition holds. False if it does not within so many seconds.</summary>
    internal static bool Wait(Fleet fleet, float seconds, Func<bool> until, Action? each = null)
    {
        for (float time = 0f; time < seconds; time += Tick)
        {
            if (until())
                return true;
            fleet.Advance(Tick);
            each?.Invoke();
        }
        return until();
    }

    private static void ToSignal(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, -900, true);
        var plan = fleet.Send(train, Destination.Joint(s.ExitMain.NodeId));
        check(plan is { IsValid: true, Reverses: false } && Mathf.Abs(plan.Length - (1150 - 8.4f - 5f)) < 1f, $"a trip to a signal is planned ({plan.Length:0} m)");
        float fastest = 0f;
        bool sawRoute = false, passed = false;
        bool arrived = Wait(fleet, 120f, () => train.Trip == null, () =>
        {
            fastest = Mathf.Max(fastest, train.Speed * 3.6f);
            sawRoute |= s.Control.RouteFrom(s.Entry.Id) != null;
            passed |= Nose(fleet, train).X > -590 && s.Shows(s.Entry) != "Stůj";
        });
        check(arrived && train.Notice == "V cíli" && Mathf.Abs(Nose(fleet, train).X - 245) < 0.1f, $"it stops 5 m before the signal ({Nose(fleet, train).X:0.0})");
        check(fastest is > 90 and <= 140.01f, $"at up to {fastest:0} km/h");
        check(sawRoute && !passed && s.Control.Routes.Count == 0, "its route is set, closed behind it and released");
        check(!fleet.PlanTrip(train, Destination.Joint(s.ExitMain.NodeId)).IsValid, "it is there already");

        fleet.Send(train, Destination.Joint(NodeAt(s, 1500)));
        check(Wait(fleet, 200f, () => train.Trip == null) && Mathf.Abs(Nose(fleet, train).X - 1495) < 0.1f, "past block signals to the end of the track");
        check(s.Control.Routes.Count == 0 && s.Shows(s.Block1) == "Opakování návěsti Výstraha", "leaving the line free");

        s = new Station();
        fleet = new Fleet(s.Control);
        check(!fleet.PlanTrip(Place(s, fleet, -900, true, Wagon), Destination.Joint(s.ExitMain.NodeId)).IsValid, "wagons alone do not go anywhere");
    }

    private static void Speeds(Action<bool, string> check)
    {
        var s = new Station();
        s.Place(-300, 0, East, SignalType.SpeedBoard);
        s.Network.ChangeSignal(s.Network.Signals.Values.Single(x => x.Type == SignalType.SpeedBoard).Id, SignalType.SpeedBoard, 60);
        s.Network.PlaceSignal(s.Network.AnchorAt(new Vector2(0, 0), 1f), East, SignalType.SpeedBoard, 100);
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, -850, true, Eso, Wagon, Wagon, Wagon, Wagon);
        float length = train.Length;
        fleet.Send(train, Destination.Joint(s.Block1.NodeId));
        float slow = 0f, before = 0f, after = 0f;
        Wait(fleet, 200f, () => train.Trip == null, () =>
        {
            float nose = Nose(fleet, train).X, speed = train.Speed * 3.6f;
            if (nose < -300)
                before = Mathf.Max(before, speed);
            else if (nose < length)
                slow = Mathf.Max(slow, speed);
            else
                after = Mathf.Max(after, speed);
        });
        check(before > 75f && slow <= 60.5f && after is > 75f and < 100.5f, $"a board holds for the whole train: {before:0}, {slow:0}, {after:0} km/h");

        Fast(check);

        // The same train without most of its weight speeds up faster.
        float Seconds(params VehicleType[] vehicles)
        {
            var station = new Station();
            var trains = new Fleet(station.Control);
            var one = Place(station, trains, -850, true, vehicles);
            trains.Send(one, Destination.Joint(station.ExitMain.NodeId));
            float time = 0f;
            Wait(trains, 100f, () => one.Speed * 3.6f > 70f, () => time += Tick);
            return time;
        }
        float light = Seconds(Eso), heavy = Seconds(Eso, Wagon, Wagon, Wagon, Wagon, Wagon);
        check(light < heavy && heavy < 60f, $"wagons make it slower: {light:0} and {heavy:0} s to 70 km/h");
    }

    /// <summary>More than 160 km/h needs ETCS, a fast train and gentle curves.</summary>
    private static void Fast(Action<bool, string> check)
    {
        var express = VehicleType.Vectron with { Supplies = [] };
        float Fastest(bool etcs, int board, float radius)
        {
            var network = new TrackNetwork();
            var curves = new List<TrackCurve> { new(new Vector2(-1500, 0), 0f, 5000f, 0f) };
            if (radius > 0f)
                curves.Add(new TrackCurve(curves[0].End, 0f, 1500f, 1f / radius));
            network.Build(TrackAnchor.Free(curves[0].Start), TrackAnchor.Free(curves[^1].End), curves, new TrackEquipment(Etcs: etcs));
            if (board > 0)
                network.PlaceSignal(network.AnchorAt(new Vector2(-1450, 0), 1f), East, SignalType.SpeedBoard, board);
            var fleet = new Fleet(new Interlocking(network));
            var train = fleet.Place(network.Find(new Vector2(-1480, 0), 1f)!.Value, true, [express]);
            fleet.Send(train, Destination.Joint(network.Nodes.Values.MinBy(n => n.Position.DistanceTo(curves[^1].End))!.Id));
            float fastest = 0f;
            Wait(fleet, 200f, () => train.Trip == null, () =>
            {
                if (radius <= 0f || Nose(fleet, train).X > 3500)
                    fastest = Mathf.Max(fastest, train.Speed * 3.6f);
            });
            return fastest;
        }
        float plain = Fastest(false, 200, 0f), equipped = Fastest(true, 200, 0f);
        check(Mathf.Abs(plain - 160) < 1f && Mathf.Abs(equipped - 200) < 1f, $"200 km/h only with ETCS ({plain:0} and {equipped:0})");
        float bend = Fastest(true, 200, 1400f);
        check(bend is > 145f and <= 160.5f, $"and not in a bend of 1400 m ({bend:0})");

        // A switch for 170 km/h: lights cannot show that, the driver knows it.
        var fork = new TrackNetwork();
        var main = new TrackCurve(Vector2.Zero, 0f, 1000f, 0f);
        fork.Build(TrackAnchor.Free(main.Start), TrackAnchor.Free(main.End), [main], new TrackEquipment(Etcs: true));
        var leg = new TrackCurve(new Vector2(300, 0), 0f, 300f, 1 / 3500f);
        fork.Build(fork.AnchorAt(leg.Start, 0.1f), TrackAnchor.Free(leg.End), [leg], new TrackEquipment(Etcs: true));
        var control = new Interlocking(fork);
        var curved = fork.Segments.Values.Single(s => !s.Curve.IsStraight);
        check(SignalAspect.SpeedForRadius(3500f) == 0 && control.SpeedOn(new TrackTravel(curved.Id, true)) == 170, "a fast switch still has its limit");
    }

    private static void Detours(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        Place(s, fleet, 100, true);
        var train = Place(s, fleet, -900, true);
        check(fleet.Send(train, Destination.Joint(s.Block1.NodeId)).IsValid, "a trip can pass a station with a train in it");
        bool usedLoop = false;
        float fastest = 0f;
        bool arrived = Wait(fleet, 300f, () => train.Trip == null, () =>
        {
            usedLoop |= Nose(fleet, train).Y > 14f;
            if (train.Way.Any(w => !s.Network.Segments[w.Travel.SegmentId].Curve.IsStraight))
                fastest = Mathf.Max(fastest, train.Speed * 3.6f);
        });
        int allowed = s.Network.Segments.Values.Where(x => !x.Curve.IsStraight).Min(x => SignalAspect.SpeedForRadius(x.Curve.Radius));
        check(arrived && usedLoop && train.Notice == "V cíli", "it goes round it through the loop");
        check(fastest <= allowed + 0.5f, $"no faster than the switches allow ({fastest:0} of {allowed} km/h)");

        // The way is taken only after the train has set off.
        s = new Station();
        fleet = new Fleet(s.Control);
        train = Place(s, fleet, -950, true);
        fleet.Send(train, Destination.Joint(s.Block1.NodeId));
        Place(s, fleet, 100, true);
        check(Wait(fleet, 300f, () => train.Trip == null) && train.Notice == "V cíli", "it finds another way when its own is taken later");
    }

    private static void Following(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var first = Place(s, fleet, 0, true, Eso, Wagon, Wagon);
        var second = Place(s, fleet, -700, true);
        fleet.Send(first, Destination.Joint(s.FarEntry.NodeId));
        fleet.Send(second, Destination.Joint(s.Block2.NodeId));
        float closest = float.PositiveInfinity;
        void Measure() => closest = Mathf.Min(closest, Nose(fleet, first).X - first.Length - Nose(fleet, second).X);
        bool both = Wait(fleet, 400f, () => first.Trip == null && second.Trip == null, Measure);
        check(both && first.Notice == "V cíli" && second.Notice == "V cíli", "two trains follow each other");
        check(closest > 50f, $"never close ({closest:0} m)");

        fleet.Send(second, Destination.Joint(s.FarEntry.NodeId));
        Wait(fleet, 60f, () => false, Measure);
        check(second.Speed == 0f && second.Trip?.Problem != null && Nose(fleet, second).X < 1000, $"one waits for the block to clear ({second.Trip?.Problem})");
        fleet.Send(first, Destination.Joint(NodeAt(s, 1500)));
        check(Wait(fleet, 200f, () => second.Trip == null) && second.Notice == "V cíli", "and goes on once it has");

        // Without any signal between them.
        s = new Station();
        fleet = new Fleet(s.Control);
        first = Place(s, fleet, 1450, true);
        second = Place(s, fleet, 1410, true);
        fleet.Send(second, Destination.Joint(NodeAt(s, 1500)));
        Wait(fleet, 30f, () => false);
        check(second.Speed == 0f && Mathf.Abs(Nose(fleet, second).X - (1450 - 8.4f - 5f)) < 0.1f, "it does not run into a train standing ahead");
    }

    private static void Opposing(Action<bool, string> check)
    {
        var s = new Station();
        s.Place(850, 0, West, SignalType.Block);
        var westEntry = s.Place(600, 0, West, SignalType.Entry);
        var westExit = s.Place(-450, 0, West, SignalType.Exit);
        var fleet = new Fleet(s.Control);
        var eastbound = Place(s, fleet, 100, true);
        var westbound = Place(s, fleet, 1450, false);
        check(fleet.Send(eastbound, Destination.Joint(s.FarEntry.NodeId)).IsValid, "one way over a single line");
        fleet.Advance(1f);
        check(fleet.Send(westbound, Destination.Joint(westEntry.NodeId)).IsValid, "and one the other way");
        Wait(fleet, 200f, () => eastbound.Trip == null);
        check(eastbound.Notice == "V cíli" && westbound.Speed == 0f && westbound.Trip != null && Nose(fleet, westbound).X > 1400,
            $"the later one waits in its station ({westbound.Trip?.Problem})");
        check(westExit.IsControlled, "both keep their places");
    }

    private static void Reversing(Action<bool, string> check)
    {
        var s = new Station();
        var west = s.Place(-450, 0, West, SignalType.Exit);
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, 100, true, Eso, Wagon);
        var before = fleet.StancesOf(train);
        var plan = fleet.Send(train, Destination.Joint(west.NodeId));
        var after = fleet.StancesOf(train);
        check(plan is { IsValid: true, Reverses: true } && train.IsReversed, "a train goes back if its destination lies there");
        check(before.Zip(after).All(p => p.First.Front.DistanceTo(p.Second.Front) < 0.01f && p.First.Rear.DistanceTo(p.Second.Rear) < 0.01f),
            "changing direction moves nothing");
        check(Wait(fleet, 200f, () => train.Trip == null) && Mathf.Abs(Nose(fleet, train).X - -445) < 0.1f, "and stops at that signal");
        check(fleet.StancesOf(train)[0].Middle.X > fleet.StancesOf(train)[1].Middle.X, "with the vehicles in the same order");
    }

    private static void Stopping(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, -900, true);
        fleet.Send(train, Destination.Joint(s.FarEntry.NodeId));
        Wait(fleet, 60f, () => Nose(fleet, train).X > -500);
        float from = Nose(fleet, train).X, speed = train.Speed;
        fleet.Stop(train);
        check(train.Speed == speed && train.Trip != null, "a cancelled trip does not stop it dead");
        Wait(fleet, 90f, () => train.Trip == null);
        check(train.Speed == 0f && Nose(fleet, train).X - from > 200 && s.Control.Routes.Count == 0, "it brakes and then gives up its routes");
        check(fleet.Send(train, Destination.Joint(s.ExitMain.NodeId)).IsValid && Wait(fleet, 90f, () => train.Trip == null) && train.Notice == "V cíli", "and can be sent on");

        fleet.Send(train, Destination.Joint(s.Block1.NodeId));
        fleet.Advance(3f);
        check(s.Control.Routes.Count > 0, "a train on its way holds a route");
        fleet.Remove(train.Id);
        check(s.Control.Routes.Count == 0, "which goes when the train is removed");
    }

    private static void EditedTrack(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, -900, true, Eso, Wagon, Wagon);
        fleet.Send(train, Destination.Joint(s.ExitMain.NodeId));
        Wait(fleet, 60f, () => Nose(fleet, train).X > -700);
        var nose = Nose(fleet, train);
        s.Place(nose.X - 30, 0, East, SignalType.Distant);
        check(Nose(fleet, train).DistanceTo(nose) < 0.05f && train.Way.Count == 2 && train.Trip != null, "track may be split under a moving train");
        s.Network.Undo();
        check(Nose(fleet, train).DistanceTo(nose) < 0.05f && train.Way.Count == 1 && train.Trip != null, "and joined again");
        s.Place(-200, 0, East, SignalType.Route);
        check(Wait(fleet, 200f, () => train.Trip == null) && train.Notice == "V cíli", "a new signal on the way gets its own route");

        fleet.Send(train, Destination.Joint(s.FarEntry.NodeId));
        Wait(fleet, 60f, () => Nose(fleet, train).X > 350);
        s.Network.Remove([s.SegmentAt(1100)]);
        check(train.Trip is { IsCancelled: true }, "a trip ends when its track is taken away");
        Wait(fleet, 90f, () => train.Trip == null);
        check(train.Notice == "Cesta k cíli už nevede" && train.Speed == 0f && Nose(fleet, train).X < 1000, "the train stops before the gap");
    }

    private static void WithoutSignals(Action<bool, string> check)
    {
        // Out of a siding with no signal at all, over a switch that lies for the main track.
        var s = new Station();
        var siding = s.Network.Nodes[s.ExitLoop.NodeId].Position;
        foreach (int id in s.Network.Signals.Keys.ToList())
            s.Network.RemoveSignal(id);
        var fleet = new Fleet(s.Control);
        var place = s.Network.Find(siding + new Vector2(-30, 0), 10f)!.Value;
        bool along = Mathf.Cos(s.Network.Segments[place.SegmentId].Curve.HeadingAt(place.Distance)) > 0f;
        var train = fleet.Place(place, along, [Eso]);
        fleet.Send(train, Destination.Joint(NodeAt(s, 1500)));
        fleet.Advance(1f);
        check(s.Control.Routes.Count == 1, "the way from a siding is locked");
        check(Wait(fleet, 200f, () => train.Trip == null) && train.Notice == "V cíli" && s.Control.Routes.Count == 0, "and the train gets out of it");
    }

    /// <summary>A signal's speed ends beyond the last switch if the next one allows more (D1 articles 52, 113 and 125).</summary>
    private static void PastSwitches(Action<bool, string> check)
    {
        foreach (bool isExitClear in new[] { true, false })
        {
            var s = new Station();
            s.Network.ChangeSignal(s.Entry.Id, SignalType.Entry, 40);
            var fleet = new Fleet(s.Control);
            var train = Place(s, fleet, -900, true);
            fleet.Send(train, Destination.Joint(isExitClear ? NodeAt(s, 1500) : s.ExitMain.NodeId));
            float over = 0f, beyond = 0f;
            Wait(fleet, 200f, () => train.Trip == null, () =>
            {
                float x = Nose(fleet, train).X, speed = train.Speed * 3.6f;
                if (x is > -599f and < -400f)
                    over = Mathf.Max(over, speed);
                if (x is > -250f and < 100f)
                    beyond = Mathf.Max(beyond, speed);
            });
            check(over is > 35f and <= 40.5f, $"40 km/h over the switches ({over:0.0})");
            check(isExitClear ? beyond > 60f : beyond <= 40.5f,
                isExitClear ? $"then faster towards a clear exit ({beyond:0})" : $"but still 40 towards one at stop ({beyond:0.0})");
        }

        // Out of the loop, over the switch at the station's other end.
        var station = new Station();
        var line = new Fleet(station.Control);
        var loop = station.Network.Nodes[station.ExitLoop.NodeId].Position;
        var place = station.Network.Find(loop + new Vector2(-60, 0), 25f)!.Value;
        bool along = Mathf.Cos(station.Network.Segments[place.SegmentId].Curve.HeadingAt(place.Distance)) > 0f;
        var leaving = line.Place(place, along, [Eso]);
        line.Send(leaving, Destination.Joint(NodeAt(station, 1500)));
        float slow = 0f, soon = 0f;
        Wait(line, 200f, () => leaving.Trip == null, () =>
        {
            float x = Nose(line, leaving).X, speed = leaving.Speed * 3.6f;
            if (x is > 320f and < 410f)
                slow = Mathf.Max(slow, speed);
            if (x is > 500f and < 690f)
                soon = Mathf.Max(soon, speed);
        });
        check(slow is > 20f and <= 40.5f && soon > 50f, $"a train speeds up once it is past the last switch ({slow:0} and {soon:0} km/h)");
    }

    /// <summary>D1 article 82: no signal is put to stop before a train that could not brake any more.</summary>
    private static void Protecting(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, -950, true);
        fleet.Send(train, Destination.Joint(NodeAt(s, 1500)));
        Wait(fleet, 5f, () => s.Control.RouteFrom(s.Entry.Id) != null);
        check(s.Control.RouteFrom(s.Entry.Id) != null && fleet.FindStoppingProblem(s.Entry.Id) == null, "far from a signal its route may be cancelled");
        Wait(fleet, 60f, () => Nose(fleet, train).X > -640f);
        check(train.Speed > 15f && fleet.FindStoppingProblem(s.Entry.Id) != null, $"right before it no more, at {train.Speed * 3.6f:0} km/h");
        check(fleet.FindStoppingProblem(s.FarEntry.Id) == null, "a distant signal may still change");
        Wait(fleet, 60f, () => Nose(fleet, train).X > -500f);
        check(fleet.FindStoppingProblem(s.Entry.Id) == null, "nor does a passed one matter");
    }

    private static Destination Spot(Station s, float x, float z = 0f) =>
        Destination.OnTrack(s.Network, s.Network.Find(new Vector2(x, z), 1f)!.Value);

    /// <summary>A shunting signal is white for a train that is to pass it, and blue again behind it.</summary>
    private static void PastShuntingSignals(Action<bool, string> check)
    {
        // Out of a siding, which the train sets off from without any main signal.
        var (s, fleet, train, shunt) = InSiding();
        check(s.Shows(shunt) == "Posun zakázán", "a siding's shunting signal is blue while the train has no trip");
        fleet.Send(train, Destination.Joint(s.Block1.NodeId));
        CheckPassing(check, s, fleet, train, shunt, "out of a siding");

        // On the way of a route from a main signal, a few segments behind it.
        s = new Station();
        s.Place(-500, 0, East, SignalType.Shunting);
        shunt = s.Place(100, 0, East, SignalType.Shunting);
        fleet = new Fleet(s.Control);
        train = Place(s, fleet, -900, true);
        fleet.Send(train, Destination.Joint(s.ExitMain.NodeId));
        CheckPassing(check, s, fleet, train, shunt, "within a train route");

        // The player has set the route out of the siding already.
        (s, fleet, train, shunt) = InSiding();
        check(s.Set(shunt, s.Block1).IsValid && s.Shows(shunt) == "Posun dovolen", "a route out of a siding turns its signal white");
        fleet.Send(train, Destination.Joint(s.Block1.NodeId));
        CheckPassing(check, s, fleet, train, shunt, "along a route set by hand");
    }

    private static (Station, Fleet, Train, TrackSignal) InSiding()
    {
        var s = new Station();
        s.Network.ChangeSignal(s.ExitLoop.Id, SignalType.Shunting, 0);
        var fleet = new Fleet(s.Control);
        var place = s.Network.Find(s.Network.Nodes[s.ExitLoop.NodeId].Position + new Vector2(-60, 0), 25f)!.Value;
        bool along = Mathf.Cos(s.Network.Segments[place.SegmentId].Curve.HeadingAt(place.Distance)) > 0f;
        return (s, fleet, fleet.Place(place, along, [Eso]), s.Network.Signals[s.ExitLoop.Id]);
    }

    private static void CheckPassing(Action<bool, string> check, Station s, Fleet fleet, Train train, TrackSignal shunt, string where)
    {
        float at = s.Network.Nodes[shunt.NodeId].Position.X;
        bool whiteBefore = false, blueBehind = false, whiteBehind = false;
        bool arrived = Wait(fleet, 200f, () => train.Trip == null, () =>
        {
            float past = Nose(fleet, train).X - at;
            bool isWhite = s.Shows(shunt) == "Posun dovolen";
            if (past is > -20f and < -1f)
                whiteBefore |= isWhite;
            else if (past > 1f)
                (blueBehind, whiteBehind) = (blueBehind | !isWhite, whiteBehind | isWhite);
        });
        check(arrived && train.Notice == "V cíli", $"{where}: the train arrives ({train.Notice ?? train.Trip?.Problem})");
        check(whiteBefore, $"{where}: the shunting signal is white before the train");
        check(blueBehind && !whiteBehind, $"{where}: it is blue behind the train");
        check(s.Control.Routes.Count == 0, $"{where}: no route is left");
    }

    private static void Anywhere(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var train = Place(s, fleet, -900, true);
        bool Goes(Destination to, float seconds = 200f) =>
            fleet.Send(train, to).IsValid && Wait(fleet, seconds, () => train.Trip == null) && train.Notice == "V cíli";
        float At() => Nose(fleet, train).X;

        var plan = fleet.PlanTrip(train, Spot(s, -700));
        check(plan.IsValid && Mathf.Abs(plan.Length - (200 - 8.4f)) < 0.1f, $"a trip can end anywhere ({plan.Length:0.0} m)");
        check(Goes(Spot(s, -700)) && Mathf.Abs(At() + 700) < 0.1f, "it stops right there");
        check(!fleet.PlanTrip(train, Spot(s, -700)).IsValid, "it stands there already");

        fleet.Send(train, Spot(s, -500));
        fleet.Advance(1f);
        check(s.Control.RouteFrom(s.Entry.Id) is { IsOpen: true } && s.Shows(s.Entry) == "Opakování návěsti Výstraha", "a route may end on open track, signalled like one to a signal at stop");
        s.Network.PlaceSignal(s.Network.AnchorAt(new Vector2(-450, 0), 1f), East, SignalType.EtcsLocation);
        check(train.Trip != null && train.Trip.Path.Count > 0 && s.Control.RouteFrom(s.Entry.Id) != null, "dividing the track there changes nothing");
        check(Wait(fleet, 200f, () => train.Trip == null) && Mathf.Abs(At() + 500) < 0.1f && s.Control.Routes.Count == 0, $"it stops at the same place ({At():0.0})");
        check(Goes(Spot(s, 249)) && Mathf.Abs(At() - 245) < 0.1f, "never nearer than 5 m to a signal");
        check(Goes(Spot(s, 850)) && Mathf.Abs(At() - 850) < 0.1f, "past signals into the middle of a block");
        check(Goes(Spot(s, 300)) && train.IsReversed && Mathf.Abs(At() - 300) < 0.1f, "and back again");

        s = new Station();
        fleet = new Fleet(s.Control);
        train = Place(s, fleet, -900, true);
        check(!fleet.PlanTrip(train, Spot(s, 399)).IsValid || !fleet.PlanTrip(train, Spot(s, 385)).IsValid, "not where it would be in the way at a switch");
        check(fleet.PlanTrip(train, Spot(s, -430)).IsValid, "but before one that branches");
        fleet.Send(train, Spot(s, 850));
        Wait(fleet, 60f, () => At() > -500);
        check(!fleet.PlanTrip(train, Spot(s, At() + 50)).IsValid && train.Speed > 20f, "nor where it cannot brake any more");
        check(fleet.Send(train, Spot(s, 600)).IsValid && Wait(fleet, 90f, () => train.Trip == null) && Mathf.Abs(At() - 600) < 0.1f, "a moving train can get another destination");

        // A train standing further on the same track does not matter, one before the place does.
        s = new Station();
        fleet = new Fleet(s.Control);
        train = Place(s, fleet, -950, true);
        var other = Place(s, fleet, -700, true);
        check(Goes(Spot(s, -760)) && Mathf.Abs(At() + 760) < 0.1f, "a train beyond the place is not in the way");
        fleet.Send(train, Spot(s, -650));
        Wait(fleet, 40f, () => false);
        check(train.Trip != null && Mathf.Abs(At() - (-700 - 8.4f - 5f)) < 0.1f, "one before it is");
        fleet.Remove(other.Id);
        check(Wait(fleet, 60f, () => train.Trip == null) && Mathf.Abs(At() + 650) < 0.1f, "until it is gone");
    }

    private static void AtPlatforms(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        var plan = PlatformPlanner.Plan(s.Network, new Vector2(-100, 0), new Vector2(0, -3), new Vector2(100, -3), new(StationStyle.Modern, false, null));
        var platform = s.Network.Add(plan.Platform!);
        var train = Place(s, fleet, -900, true, Eso, Wagon);
        Destination? By(float x, float z, Train who) =>
            Destination.AtPlatform(s.Network, new Vector2(x, z), s.Network.Find(new Vector2(x, z), 3f), who.Length);
        void Arrive(Train who, float x, float z, float expected, string what)
        {
            bool arrived = By(x, z, who) is { } to && fleet.Send(who, to).IsValid && Wait(fleet, 200f, () => who.Trip == null);
            float nose = Nose(fleet, who).X;
            check(arrived && who.Notice == $"Stojí u nástupiště {platform.Number}, {s.Network.Stations[platform.StationId].Name}" && Mathf.Abs(nose - expected) < 0.2f, $"{what} ({nose:0.0})");
        }

        check(By(0, 15, train) == null && By(-500, 0, train) == null, "no platform is beside other track");
        Arrive(train, -80, -3, -100 + train.Length, "a train stops at the near end of a platform");
        Arrive(train, 5, 0, train.Length / 2f, "in its middle, if the track there is chosen");
        Arrive(train, 90, -3, 100, "and at its far end");
        Arrive(train, 0, -3, -train.Length / 2f, "in the middle also from the other side");

        s.Network.PlaceSignal(s.Network.AnchorAt(new Vector2(90, 0), 1f), East, SignalType.Route);
        var last = Place(s, fleet, -900, true, Eso);
        fleet.Remove(train.Id);
        Arrive(last, 95, -3, 85, "but before a signal that stands there");
        fleet.Remove(last.Id);
        var express = Place(s, fleet, -850, true, [Eso, .. Enumerable.Repeat(Wagon, 9)]);
        Arrive(express, -90, -3, 85, "a train longer than the platform stops with its front at the end");

        var pair = new TrackNetwork();
        foreach (float z in new[] { 0f, 10f })
        {
            var line = TrackCurve.Straight(new Vector2(-200, z), new Vector2(200, z));
            pair.Build(TrackAnchor.Free(line.Start), TrackAnchor.Free(line.End), [line], default);
        }
        pair.Add(PlatformPlanner.Plan(pair, new Vector2(-50, 0), new Vector2(0, 1), new Vector2(50, 9), new(StationStyle.Modern, false, null)).Platform!);
        float Track(float z) => Destination.AtPlatform(pair, new Vector2(0, z), pair.Find(new Vector2(0, z), 3f), 40f)!.Stops[0].Point.Y;
        check(Track(3) == 0f && Track(0) == 0f && Mathf.Abs(Track(7) - 10) < 0.01f && Mathf.Abs(Track(10) - 10) < 0.01f, "an island has two edges");
    }
}
