using System;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;
using Station = Slopsim.Tests.SignalTests.Station;

namespace Slopsim.Tests;

/// <summary>Electric locomotives go only where a wire has a voltage they are made for.</summary>
public static class PowerTests
{
    private static readonly VehicleType Pershing = VehicleType.PershingGreen;
    private static readonly VehicleType Eso = VehicleType.EsoCeskeDrahy;
    private static readonly VehicleType Diesel = VehicleType.BrejlovecCeskeDrahy;
    private static readonly VehicleType Coach = VehicleType.Bpee;

    public static void Run(Action<bool, string> check)
    {
        Voltages(check);
        Detour(check);
        Pushing(check);
        Refitting(check);
        Coasting(check);
        Waiting(check);
    }

    private static void Voltages(Action<bool, string> check)
    {
        foreach (var (wire, works) in new (Catenary, VehicleType[])[]
        {
            (Catenary.None, [Diesel]), (Catenary.Dc3kV, [Diesel, Pershing, Eso, VehicleType.Vectron, VehicleType.Zehlicka111]),
            (Catenary.Ac25kV, [Diesel, Eso, VehicleType.Vectron, VehicleType.Zehlicka210]),
        })
            foreach (var type in new[] { Diesel, Pershing, Eso, VehicleType.Vectron, VehicleType.Zehlicka111, VehicleType.Zehlicka210 })
            {
                var s = new Station();
                Wire(s, wire, s.Network.Segments.Keys.ToArray());
                var fleet = new Fleet(s.Control);
                var train = TripTests.Place(s, fleet, -900, true, type, Coach);
                var plan = fleet.Send(train, Destination.Joint(s.ExitMain.NodeId));
                bool may = works.Contains(type);
                check(plan.IsValid == may && plan.LacksPower == !may && fleet.HasPower(train) == may, $"{type.Class} and {wire}: {plan.Problem ?? "goes"}");
                check(!may || TripTests.Wait(fleet, 150f, () => train.Trip == null) && train.Notice == "V cíli", "and gets there if it may");
            }

        // From one voltage to the other.
        var (network, trains, middle) = Line(Catenary.Dc3kV, Catenary.Ac25kV);
        var eso = trains.Place(At(network, 100), true, [Eso]);
        check(trains.Send(eso, Destination.OnTrack(network, At(network, 550))).IsValid
            && TripTests.Wait(trains, 100f, () => eso.Trip == null) && TripTests.Nose(trains, eso).X > middle + 200, "one for both goes from 3 kV to 25 kV");
        var pershing = trains.Place(At(network, 100), true, [Pershing]);
        var refused = trains.PlanTrip(pershing, Destination.OnTrack(network, At(network, 400)));
        check(refused is { IsValid: false, LacksPower: true } && refused.Problem!.EndsWith("pod trolejí 3 kV"), $"one for 3 kV does not: {refused.Problem}");
        check(trains.PlanTrip(pershing, Destination.OnTrack(network, At(network, 250))).IsValid, "but it goes up to there");
        check(trains.FindMissingSupply(At(network, 400), [Pershing]) == "3 kV" && trains.FindMissingSupply(At(network, 400), [Pershing, Diesel]) == null
            && trains.FindMissingSupply(At(network, 400), [Coach]) == null, "the planner warns where one is about to be put without power");
    }

    private static void Detour(Action<bool, string> check)
    {
        var s = new Station();
        Wire(s, Catenary.Dc3kV, s.Network.Segments.Keys.ToArray());
        int straight = s.SegmentAt(0);
        Wire(s, Catenary.None, straight);
        var fleet = new Fleet(s.Control);
        var train = TripTests.Place(s, fleet, -900, true, Pershing, Coach);
        var plan = fleet.Send(train, Destination.Joint(s.Block1.NodeId));
        check(plan.IsValid && plan.Path.All(t => t.SegmentId != straight), "it goes round track without a wire");
        check(TripTests.Wait(fleet, 300f, () => train.Trip == null) && train.Notice == "V cíli", "and arrives");
    }

    private static void Pushing(Action<bool, string> check)
    {
        var (network, fleet, middle) = Line(Catenary.Dc3kV, Catenary.None);
        // Three coaches of 24.5 m go first, the locomotive's middle is 81.9 m behind.
        var pushing = fleet.Place(At(network, 150), true, [Coach, Coach, Coach, Pershing]);
        TripPlan To(Train train, float x) => fleet.PlanTrip(train, Destination.OnTrack(network, At(network, x)));
        check(To(pushing, middle + 60).IsValid && To(pushing, middle + 81).IsValid, "coaches can be pushed where there is no wire");
        check(To(pushing, middle + 84) is { IsValid: false, LacksPower: true }, "as far as the locomotive stays under it");
        fleet.Send(pushing, Destination.OnTrack(network, At(network, middle + 60)));
        check(TripTests.Wait(fleet, 120f, () => pushing.Trip == null) && Mathf.Abs(TripTests.Nose(fleet, pushing).X - middle - 60) < 0.2f, "and it does that");
        check(To(pushing, 100).IsValid, "it can pull them out again");
        fleet.Remove(pushing.Id);
        var pulling = fleet.Place(At(network, 150), true, [Pershing, Coach, Coach, Coach]);
        check(!To(pulling, middle + 60).IsValid && To(pulling, middle - 5).IsValid, "one that pulls them stops at the end of the wire");

        fleet.Remove(pulling.Id);
        var towed = fleet.Place(At(network, middle + 100), true, [Diesel, Pershing]);
        check(fleet.HasPower(towed) && To(towed, 100).IsValid && towed.NeededSupply == null, "a diesel tows an electric one anywhere");
        var dead = fleet.Place(At(network, middle + 200), true, [Pershing]);
        check(To(dead, 100).Problem == "Vlak tu nemá proud, potřebuje trolej 3 kV", "one without a wire does not move");
    }

    private static void Refitting(Action<bool, string> check)
    {
        var (network, fleet, middle) = Line(Catenary.Dc3kV, Catenary.Dc3kV);
        var train = fleet.Place(At(network, 40), true, [Pershing]);
        fleet.Send(train, Destination.OnTrack(network, At(network, 550)));
        TripTests.Wait(fleet, 5f, () => false);
        var ahead = new[] { At(network, middle + 100).SegmentId };
        network.SetEquipment(ahead, new TrackEquipment(Catenary.Dc3kV, Etcs: true));
        check(train.Trip is { IsCancelled: false }, "other changes to the track do not matter");
        network.SetEquipment(ahead, new TrackEquipment(Catenary.Ac25kV));
        check(train.Trip is { IsCancelled: true }, "a train brakes when its wire ahead is changed");
        check(TripTests.Wait(fleet, 60f, () => train.Trip == null) && train.Notice == "Cesta dál není pod trolejí 3 kV", $"and says why: {train.Notice}");
        network.SetEquipment(ahead, new TrackEquipment(Catenary.Dc3kV));
        check(fleet.Send(train, Destination.OnTrack(network, At(network, 550))).IsValid, "it goes on once that is put right");
    }

    private static void Coasting(Action<bool, string> check)
    {
        foreach (var type in new[] { Eso, VehicleType.Vectron, Diesel })
        {
            var (network, fleet) = Neutral();
            var train = fleet.Place(At(network, 60), true, [type, Coach, Coach]);
            check(fleet.Send(train, Destination.OnTrack(network, At(network, 1100))).IsValid, $"{type.Class} may go through a neutral section");
            bool wasFed = false, wasDead = false, isEverWrong = false;
            TripTests.Wait(fleet, 120f, () =>
            {
                float nose = TripTests.Nose(fleet, train).X;
                bool isUnder = nose > 500.1f && nose - type.Length < 599.9f, isOut = nose < 499.9f || nose - type.Length > 600.1f;
                isEverWrong |= type != Diesel && (isUnder && fleet.HasPower(train) || isOut && !fleet.HasPower(train));
                (wasFed, wasDead) = (wasFed || fleet.HasPower(train), wasDead || !fleet.HasPower(train));
                return train.Trip == null;
            });
            check(train.Notice == "V cíli" && wasFed && wasDead == (type != Diesel) && !isEverWrong, "and has no power while any part of it is there, unless it needs none");
        }

        var (track, trains) = Neutral();
        TripPlan To(Train train, float x) => trains.PlanTrip(train, Destination.OnTrack(track, At(track, x)));
        var eso = trains.Place(At(track, 300), true, [Eso]);
        check(To(eso, 550) is { IsValid: false, Problem: "Vlak by zastavil v neutrálním úseku bez proudu" }, $"no train is sent into it: {To(eso, 550).Problem}");
        check(To(eso, 499).IsValid && To(eso, 610) is { IsValid: false } && To(eso, 620).IsValid, "but right before it and beyond it");
        var pershing = trains.Place(At(track, 200), true, [Pershing]);
        check(To(pershing, 700) is { IsValid: false, LacksPower: true }, "one for 3 kV must not go to the other side");

        // Cancelling a trip must not leave it inside.
        trains.Remove(pershing.Id);
        trains.Send(eso, Destination.OnTrack(track, At(track, 1100)));
        TripTests.Wait(trains, 60f, () => TripTests.Nose(trains, eso).X > 480);
        trains.Stop(eso);
        check(TripTests.Wait(trains, 90f, () => eso.Trip == null) && trains.HasPower(eso) && TripTests.Nose(trains, eso).X > 600,
            $"a cancelled trip ends beyond it, at {TripTests.Nose(trains, eso).X:0}");

        // Two locomotives far apart keep each other going.
        (track, trains) = Neutral();
        var pair = trains.Place(At(track, 100), true, [Eso, Coach, Coach, Coach, Coach, Coach, Eso]);
        check(To(pair, 560).IsValid, "one end may stop there if the locomotive at the other has power");

        (track, trains) = Neutral();
        eso = trains.Place(At(track, 550), true, [Eso]);
        check(!trains.HasPower(eso) && To(eso, 700) is { IsValid: false, LacksPower: true }, "one put inside it cannot set off");
    }

    private static void Waiting(Action<bool, string> check)
    {
        // The signal beyond is so close that a train standing at it would not have got out.
        var (network, fleet) = Neutral();
        foreach (float x in new[] { 610f, 900f })
            network.PlaceSignal(network.AnchorAt(new Vector2(x, 0), 0.5f), 0f, SignalType.Block);
        var ahead = fleet.Place(At(network, 700), true, [Eso]);
        var train = fleet.Place(At(network, 200), true, [Eso, Coach]);
        check(fleet.Send(train, Destination.OnTrack(network, At(network, 850))).IsValid, "a trip after another train");
        bool isPast = TripTests.Wait(fleet, 60f, () => TripTests.Nose(fleet, train).X > 500);
        float nose = TripTests.Nose(fleet, train).X;
        check(!isPast && train.Speed == 0f && Mathf.Abs(nose - (500 - Electrification.RunUp)) < 1f, $"it waits where it has room to gain speed again, at {nose:0}");
        check(train.Trip!.Problem == "Čeká před neutrálním úsekem, až za ním bude volno", $"and says why: {train.Trip.Problem}");
        fleet.Send(ahead, Destination.OnTrack(network, At(network, 1200)));
        check(TripTests.Wait(fleet, 200f, () => train.Trip == null) && train.Notice == "V cíli", "it goes on once there is room");
    }

    /// <summary>500 m under 3 kV, 100 m neutral and 700 m under 25 kV.</summary>
    private static (TrackNetwork Network, Fleet Fleet) Neutral()
    {
        var network = new TrackNetwork();
        var fleet = new Fleet(new Interlocking(network));
        float from = 0f;
        foreach (var (length, wire) in new[] { (500f, Catenary.Dc3kV), (100f, Catenary.Neutral), (700f, Catenary.Ac25kV) })
        {
            var curve = new TrackCurve(new Vector2(from, 0), 0f, length, 0f);
            network.Build(network.AnchorAt(curve.Start, 0.1f), TrackAnchor.Free(curve.End), [curve], new TrackEquipment(wire));
            from += length;
        }
        return (network, fleet);
    }

    /// <summary>600 m of track, the second half fitted differently, and where that begins.</summary>
    private static (TrackNetwork Network, Fleet Fleet, float Middle) Line(Catenary first, Catenary second)
    {
        const float middle = 300f;
        var network = new TrackNetwork();
        var fleet = new Fleet(new Interlocking(network));
        foreach (var (from, wire) in new[] { (0f, first), (middle, second) })
        {
            var curve = new TrackCurve(new Vector2(from, 0), 0f, middle, 0f);
            network.Build(network.AnchorAt(curve.Start, 0.1f), TrackAnchor.Free(curve.End), [curve], new TrackEquipment(wire));
        }
        return (network, fleet, middle);
    }

    private static TrackPosition At(TrackNetwork network, float x) => network.Find(new Vector2(x, 0), 1f)!.Value;

    private static void Wire(Station s, Catenary wire, params int[] segments) => s.Network.SetEquipment(segments, new TrackEquipment(wire));
}
