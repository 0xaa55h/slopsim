using System;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>Routes, blocks and what signals show, without a scene.</summary>
public static class SignalTests
{
    private const float East = 0f;
    private const float West = Mathf.Pi;

    public static void Run(Action<bool, string> check)
    {
        Placing(check);
        Speeds(check);
        StationRoutes(check);
        Releasing(check);
        BlockLine(check);
        OpposingTrains(check);
        OtherSignals(check);
        Editing(check);
        Paths(check);
        Sections(check);
        SetSpeeds(check);
        Changing(check);
        ShortDistances(check);
        Faults(check);
    }

    /// <summary>D1 articles 79 and 115, and picture A.10.</summary>
    private static void ShortDistances(Action<bool, string> check)
    {
        var s = new Station();
        s.Lay(-1000, 300, 1500, 300);
        // 900, 800 and 600 m apart, the last one at stop.
        var a = s.Place(-900, 300, East, SignalType.Block);
        var b = s.Place(0, 300, East, SignalType.Block);
        var c = s.Place(800, 300, East, SignalType.Block);
        s.Place(1400, 300, East, SignalType.Entry);
        var board = s.Network.PlaceSignal(s.Network.AnchorAt(new Vector2(-950, 300), 1f), East, SignalType.SpeedBoard, 100);
        check(s.Control.LineSpeedOn(new TrackTravel(s.SegmentAt(1000, 300), true)) == 100
            || s.Control.LineSpeedOn(new TrackTravel(s.SegmentAt(1000, 300), false)) == 100, "a board holds far along the line");
        check(s.Shows(c) == "Opakování návěsti Výstraha", $"600 m is too short at 100 km/h ({s.Shows(c)})");
        check(s.Control.AspectOf(c) is { UpperYellow: Lamp.On, White: Lamp.On, Green: Lamp.Off }, "which white under yellow tells");
        check(s.Shows(b) == "Výstraha", $"so the signal before warns of the stop as well ({s.Shows(b)})");
        check(s.Shows(a) == "Volno", $"and the one before that is clear ({s.Shows(a)})");
        s.Network.ChangeSignal(board.Id, SignalType.SpeedBoard, 60);
        check(s.Shows(c) == "Výstraha" && s.Shows(b) == "Volno", $"at 60 km/h 600 m is enough ({s.Shows(c)}, {s.Shows(b)})");
        s.Network.RemoveSignal(board.Id);
        check(s.Shows(b) == "Opakování návěsti Výstraha" || s.Shows(b) == "Výstraha", "without a board the line counts as a fast one");
        check(s.Shows(c) == "Opakování návěsti Výstraha", "which needs a kilometre");
    }

    private static void Faults(Action<bool, string> check)
    {
        var s = new Station();
        check(s.Control.FindFault(s.Entry) == null && s.Control.FindFault(s.Block1) == null, "nothing wrong with the station");
        check(s.Control.FindFault(s.Entry with { Type = SignalType.Block }) != null, "a block signal must not guard a switch");
        check(s.Control.FindFault(s.Block2 with { Type = SignalType.EtcsBlock }) == null, "that is only about block signals");
        check(s.Control.FindFault(s.Place(-900, 0, East, SignalType.Distant)) != null, "a distant 300 m before its signal should be a repeater");
        check(s.Control.FindFault(s.Place(-900, 0, East, SignalType.Repeater)) == null, "a repeater may be there");

        var marker = s.Place(-600, 0, East, SignalType.EtcsStop);
        check(s.Control.AspectOf(marker) == SignalAspect.ShuntingForbidden, "an ETCS marker at stop shows steady blue");
        s.Set(marker, s.ExitMain);
        check(s.Control.AspectOf(marker) == SignalAspect.EtcsProceed, "and flashes for a train");
    }

    private static void Changing(Action<bool, string> check)
    {
        var s = new Station();
        s.Set(s.Entry, s.ExitMain);
        s.Network.ChangeSignal(s.Entry.Id, SignalType.Entry, 60);
        check(s.Control.Routes.Count == 1 && s.Shows(s.Network.Signals[s.Entry.Id]) == "Rychlost 60 km/h a opakování návěsti Výstraha", "changing the speed keeps the route");
        s.Network.Undo();
        check(s.Network.Signals[s.Entry.Id].Speed == 0, "a change can be undone");
        s.Network.ChangeSignal(s.ExitMain.Id, SignalType.Distant, 0);
        check(s.Network.Signals[s.ExitMain.Id].Type == SignalType.Distant && s.Control.Routes.Count == 0, "a route that ends at no signal dissolves");

        s = new Station();
        s.Set(s.Entry, s.ExitMain);
        var turned = s.Network.TurnSignal(s.Entry.Id);
        check(turned.Ahead != s.Entry.Ahead && turned.NodeId == s.Entry.NodeId && s.Control.Routes.Count == 0, "turning a signal drops its route");
        s.Place(-600, 0, East, SignalType.Distant);
        check(!s.Network.CanTurnSignal(turned.Id), "it cannot turn where another one stands");
    }

    /// <summary>
    /// Station with a main track and a loop on the +Z side, then open line east with two block signals.
    /// </summary>
    internal sealed class Station
    {
        public readonly TrackNetwork Network = new();
        public readonly Interlocking Control;
        public readonly TrackSignal Entry, ExitMain, ExitLoop, Block1, Block2, FarEntry, FarExit;

        public Station()
        {
            Lay(-1000, 0, 1500, 0);
            Lay(-400, 0, -320, 15);
            Lay(400, 0, 320, 15);
            Lay(-320, 15, 320, 15);
            Control = new Interlocking(Network);
            Entry = Place(-600, 0, East, SignalType.Entry);
            ExitMain = Place(250, 0, East, SignalType.Exit);
            var loop = Network.Segments.Values.Where(s => s.Curve.MayBeWithin(new Vector2(200, 25), 30))
                .Select(s => s.Curve.PointAt(s.Curve.ClosestDistance(new Vector2(200, 60)))).MaxBy(p => p.Y);
            ExitLoop = Place(loop.X, loop.Y, East, SignalType.Exit);
            Block1 = Place(700, 0, East, SignalType.Block);
            Block2 = Place(1000, 0, East, SignalType.Block);
            FarEntry = Place(1300, 0, East, SignalType.Entry);
            FarExit = Place(1400, 0, West, SignalType.Exit);
        }

        public void Lay(float x1, float z1, float x2, float z2)
        {
            var start = Network.AnchorAt(new Vector2(x1, z1), 1f);
            var end = Network.AnchorAt(new Vector2(x2, z2), 1f);
            var plan = TrackPlanner.Plan(Network, start, end);
            if (!plan.IsValid)
                throw new InvalidOperationException($"Test track {x1},{z1} to {x2},{z2}: {plan.Problem}");
            Network.Build(start, end, plan.Curves, default);
        }

        public TrackSignal Place(float x, float z, float heading, SignalType type) =>
            Network.PlaceSignal(Network.AnchorAt(new Vector2(x, z), 1f), heading, type);

        public int SegmentAt(float x, float z = 0f) => Network.Find(new Vector2(x, z), 1f)!.Value.SegmentId;

        public RoutePlan Set(TrackSignal from, TrackSignal to) => Control.SetRoute(from.Id, to.NodeId);

        public string Shows(TrackSignal signal) => Control.AspectOf(signal).Describe();
    }

    private static void Placing(Action<bool, string> check)
    {
        var station = new Station();
        var network = station.Network;
        int segments = network.Segments.Count;
        var west = station.Place(700, 0, West, SignalType.Block);
        check(network.Segments.Count == segments, "a second signal at a joint does not split the track");
        check(west.NodeId == station.Block1.NodeId && west.Ahead != station.Block1.Ahead, "both directions share a joint");
        station.Place(700, 0, West, SignalType.Distant);
        check(network.Signals.Values.Count(s => s.NodeId == west.NodeId) == 2, "placing again replaces the signal");
        check(!network.CanPlaceSignal(network.AnchorAt(new Vector2(-400, 0), 1f)), "no signal on a switch");
        check(network.AnchorAt(new Vector2(700, 0), 1f).Headings.Count == 0, "no switch at a signal");
        check(!network.CanPlaceSignal(network.AnchorAt(new Vector2(0, 300), 1f)), "no signal away from track");

        int count = network.Signals.Count;
        network.RemoveSignal(west.Id + 1);
        check(network.Signals.Count == count - 1, "signal is removed");
        network.Undo();
        check(network.Signals.Count == count, "undo restores a signal");
    }

    private static void Speeds(Action<bool, string> check)
    {
        foreach (var (radius, speed) in new[] { (190f, 40), (300f, 40), (500f, 60), (760f, 80), (1200f, 100), (1750f, 120), (4000f, 0) })
            check(SignalAspect.SpeedForRadius(radius) == speed, $"radius {radius} m gives {speed} km/h");

        // D1 article 113.
        var aspect = SignalAspect.Expecting(false, 80).WithSpeed(40);
        check(aspect is { Green: Lamp.Slow, LowerYellow: Lamp.On, UpperYellow: Lamp.Off, Red: Lamp.Off }, "speed 40, expect 80");
        aspect = SignalAspect.Expecting(true, 0).WithSpeed(60);
        check(aspect is { UpperYellow: Lamp.On, LowerYellow: Lamp.On, Speed: 60 }, "speed 60 and caution");
        aspect = SignalAspect.Expecting(false, 120);
        check(aspect is { Green: Lamp.Fast, Expect120: true }, "expect 120");
    }

    private static void StationRoutes(Action<bool, string> check)
    {
        var s = new Station();
        check(s.Shows(s.Entry) == "Stůj", "entry is at stop without a route");
        var plan = s.Set(s.Entry, s.ExitMain);
        check(plan.IsValid && s.Shows(s.Entry) == "Opakování návěsti Výstraha", $"straight route, exit at stop ({plan.Problem}, {s.Shows(s.Entry)})");
        check(!s.Set(s.Entry, s.ExitLoop).IsValid, "conflicting route is refused");
        check(s.Set(s.ExitMain, s.Block1).IsValid && s.Shows(s.Entry) == "Volno", "exit clears, entry follows");

        s = new Station();
        plan = s.Set(s.Entry, s.ExitLoop);
        check(plan.IsValid && s.Shows(s.Entry).StartsWith("Rychlost "), $"route into the loop is slower ({s.Shows(s.Entry)})");
        int speed = s.Control.AspectOf(s.Entry).Speed;
        check(s.Set(s.ExitMain, s.Block1).IsValid, "a route on the main beyond the loop's entry does not conflict");
        check(!s.Set(s.ExitLoop, s.Block1).IsValid, "two exits onto the same line conflict");
        s.Control.Cancel(s.Control.RouteFrom(s.Entry.Id)!);
        check(s.Shows(s.Entry) == "Stůj", "cancelled route goes to stop");
        check(speed >= 40, $"loop speed is signalled ({speed})");

        s = new Station();
        plan = s.Set(s.Entry, s.Block1);
        check(plan.IsValid && plan.Routes.Count == 2, "passing through sets both routes");
        s = new Station();
        s.Control.SetOccupied(s.SegmentAt(500), true);
        check(!s.Set(s.Entry, s.Block1).IsValid && s.Control.Routes.Count == 0, "a blocked exit sets nothing at all");
        check(!s.Control.Plan(s.ExitMain.Id, s.Entry.NodeId).IsValid, "no route backwards");
        check(!s.Control.Plan(s.Block1.Id, s.Block2.NodeId).IsValid, "block signals take no routes");

        s = new Station();
        s.Set(s.Entry, s.ExitLoop);
        s.Set(s.ExitLoop, s.Block1);
        s.Place(-900, 0, East, SignalType.Distant);
        var distant = s.Network.Signals.Values.Single(x => x.Type == SignalType.Distant);
        check(s.Shows(distant) == $"Očekávejte rychlost {speed} km/h", $"distant announces the entry's speed ({s.Shows(distant)})");
    }

    private static void Releasing(Action<bool, string> check)
    {
        var s = new Station();
        s.Set(s.Entry, s.ExitMain);
        var way = s.Control.RouteFrom(s.Entry.Id)!.Path.Select(t => t.SegmentId).ToList();
        check(way.Count == 2, "route runs over the switch");
        s.Control.SetOccupied(way[0], true);
        check(s.Shows(s.Entry) == "Stůj", "signal drops as the train passes");
        s.Control.SetOccupied(way[1], true);
        check(s.Control.IsLocked(way[0]), "track under the train stays locked");
        s.Control.SetOccupied(way[0], false);
        check(!s.Control.IsLocked(way[0]) && s.Control.Routes.Count == 0, "route is released behind the train");
        s.Control.SetOccupied(way[1], false);
        check(s.Shows(s.Entry) == "Stůj", "signal does not clear again by itself");
        check(s.Set(s.Entry, s.ExitLoop).IsValid, "released track can be used again");
    }

    private static void BlockLine(Action<bool, string> check)
    {
        var s = new Station();
        check(s.Shows(s.Block1) == "Opakování návěsti Výstraha" && s.Shows(s.Block2) == "Opakování návěsti Výstraha", "blocks clear up to the far entry at stop");
        s.Control.SetOccupied(s.SegmentAt(1100), true);
        check(s.Shows(s.Block2) == "Stůj" && s.Shows(s.Block1) == "Opakování návěsti Výstraha", "occupied block protects itself");
        s.Set(s.ExitMain, s.Block1);
        check(s.Shows(s.ExitMain) == "Opakování návěsti Výstraha", "a second train may follow");
        s.Control.SetOccupied(s.SegmentAt(800), true);
        check(s.Shows(s.ExitMain) == "Opakování návěsti Výstraha", "exit warns of the block at stop");
        s.Control.SetOccupied(s.SegmentAt(1100), false);
        check(s.Shows(s.Block2) == "Opakování návěsti Výstraha", "block clears behind the train");
    }

    private static void OpposingTrains(Action<bool, string> check)
    {
        var s = new Station();
        var westBlock = s.Place(850, 0, West, SignalType.Block);
        var westEntry = s.Place(600, 0, West, SignalType.Entry);
        check(s.Set(s.ExitMain, s.Block1).IsValid, "first departure gets the line");
        check(s.Shows(westBlock) == "Stůj", "opposing block signal is held");
        check(!s.Set(s.FarExit, westBlock).IsValid, "opposing departure is refused");

        // The train runs out onto the line and its route dissolves.
        var way = s.Control.RouteFrom(s.ExitMain.Id)!.Path.Select(t => t.SegmentId).ToList();
        foreach (int id in way)
            s.Control.SetOccupied(id, true);
        s.Control.SetOccupied(s.SegmentAt(800), true);
        foreach (int id in way)
            s.Control.SetOccupied(id, false);
        check(s.Control.Routes.Count == 0, "departure route has dissolved");
        var plan = s.Set(s.FarExit, westBlock);
        check(!plan.IsValid, $"still refused while the train is on the line ({plan.Problem})");
        s.Control.SetOccupied(s.SegmentAt(800), false);
        check(s.Set(s.FarExit, westBlock).IsValid, "allowed once the line is empty");
        check(s.Shows(s.Block1) == "Stůj" && s.Shows(westBlock) == "Opakování návěsti Výstraha", "line has turned around");
        check(!s.Set(s.ExitMain, s.Block1).IsValid, "now the first station is refused");
        check(westEntry.IsControlled, "line ends at the entry signal");
    }

    private static void OtherSignals(Action<bool, string> check)
    {
        var s = new Station();
        var shunt = s.Place(-500, 0, East, SignalType.Shunting);
        check(s.Shows(shunt) == "Posun zakázán", "shunting signal is blue by default");
        s.Set(s.Entry, s.ExitMain);
        check(s.Control.Routes.Count == 1 && s.Shows(shunt) == "Posun dovolen", "train route clears shunting signals it passes");
        s.Control.Cancel(s.Control.Routes[0]);

        s.Control.SetOccupied(s.SegmentAt(0), true);
        check(!s.Set(s.Entry, s.ExitMain).IsValid, "train route onto occupied track is refused");
        check(s.Set(shunt, s.ExitMain).IsValid && s.Shows(shunt) == "Posun dovolen", "shunting onto occupied track is allowed");

        s = new Station();
        shunt = s.Place(-500, 0, East, SignalType.Shunting);
        s.Set(s.Entry, shunt);
        check(s.Shows(s.Entry) == "Posun dovolen", "main signal shows white for a shunting route");

        s = new Station();
        var repeater = s.Place(-50, 0, East, SignalType.Repeater);
        s.Set(s.ExitMain, s.Block1);
        check(s.Shows(repeater) == "Opakování návěsti Volno", "repeater adds a white light");
        check(s.Set(s.Entry, s.ExitMain).IsValid && s.Control.Routes.Count == 2, "routes run past repeaters");
        var marker = s.Place(1000, 0, East, SignalType.EtcsBlock);
        check(s.Control.AspectOf(marker) == SignalAspect.EtcsProceed, "free ETCS block marker flashes blue");
        s.Control.SetOccupied(s.SegmentAt(1100), true);
        check(s.Control.AspectOf(marker) == SignalAspect.Dark, "occupied ETCS block marker is dark");
        check(s.Shows(s.Block1) == "Opakování návěsti Výstraha", "a light signal warns of an ETCS marker at stop");
    }

    private static void Editing(Action<bool, string> check)
    {
        var s = new Station();
        s.Set(s.Entry, s.ExitMain);
        var route = s.Control.Routes.Single();
        s.Control.MarkOccupied([s.SegmentAt(-100)], true);
        s.Place(-550, 0, East, SignalType.Distant);
        s.Place(-50, 0, East, SignalType.SpeedBoard);
        check(s.Control.Routes.Contains(route) && route.Path.All(t => s.Network.Segments.ContainsKey(t.SegmentId)),
            "a board or distant under a route leaves it set");
        check(s.Control.Occupied.Contains(s.SegmentAt(-100)) && s.Control.Occupied.Contains(s.SegmentAt(0)),
            "occupied track stays occupied when a board splits it");
        s.Network.Undo();
        s.Network.Undo();
        check(s.Control.Routes.Contains(route) && s.Control.Occupied.Count == 1, "and when that is undone");
        s.Control.MarkOccupied(s.Control.Occupied.ToList(), false);
        check(s.Shows(s.Entry) == "Opakování návěsti Výstraha", "the route still clears its signal");
        s.Place(-100, 0, East, SignalType.Route);
        check(s.Control.Routes.Count == 0 && s.Shows(s.Entry) == "Stůj", "a main signal in the middle cancels the route");
        s.Network.Undo();
        s.Set(s.Entry, s.ExitMain);
        s.Network.RemoveSignal(s.ExitMain.Id);
        check(s.Control.Routes.Count == 0, "removing the end signal cancels the route");

        // A closed circle with one block signal must not run forever.
        var network = new TrackNetwork();
        var control = new Interlocking(network);
        void Join(Vector2 from, Vector2 to)
        {
            var start = network.AnchorAt(from, 1f);
            var end = network.AnchorAt(to, 1f);
            network.Build(start, end, TrackPlanner.Plan(network, start, end).Curves, default);
        }
        Join(new Vector2(0, 0), new Vector2(100, 0));
        Join(new Vector2(100, 0), new Vector2(400, 300));
        Join(new Vector2(400, 300), new Vector2(100, 600));
        Join(new Vector2(100, 600), new Vector2(0, 600));
        Join(new Vector2(0, 600), new Vector2(-300, 300));
        Join(new Vector2(-300, 300), new Vector2(0, 0));
        var signal = network.PlaceSignal(network.AnchorAt(new Vector2(50, 0), 1f), East, SignalType.Block);
        check(network.Nodes.Count == network.Segments.Count, "circle is closed");
        check(control.AspectOf(signal).Describe() == "Volno", "block signal on a circle sees itself");
    }

    private static void Paths(Action<bool, string> check)
    {
        var s = new Station();
        TrackPosition At(float x, float z = 0f) => s.Network.Find(new Vector2(x, z), 1f)!.Value;
        bool Eastwards(TrackPosition p) => Mathf.Cos(s.Network.Segments[p.SegmentId].Curve.HeadingAt(p.Distance)) > 0;

        var from = At(-900);
        var path = PathFinder.Between(s.Network, from, Eastwards(from), At(1200));
        check(path != null && Mathf.Abs(path.Length - 2100) < 0.5f, $"shortest way takes the main track ({path?.Length:0.0} m)");
        check(PathFinder.Between(s.Network, from, !Eastwards(from), At(1200)) == null, "no way in the wrong direction");
        var near = At(1250);
        from = At(1150);
        path = PathFinder.Between(s.Network, from, Eastwards(from), near);
        check(path != null && Mathf.Abs(path.Length - 100) < 0.5f, "way within one segment");
        from = At(-900);
        var loop = s.Network.Nodes[s.ExitLoop.NodeId].Position;
        path = PathFinder.Between(s.Network, from, Eastwards(from), At(loop.X, loop.Y));
        check(path is { Travels.Count: > 2 }, "a point on the loop can be reached");
    }

    private static void Sections(Action<bool, string> check)
    {
        var s = new Station();
        s.Place(-800, 0, East, SignalType.SpeedBoard);
        s.Place(-900, 0, East, SignalType.Distant);
        check(s.Network.StretchAt(s.SegmentAt(-700)).Count == 3, "boards and distants do not divide track");
        check(s.Control.SectionAt(s.SegmentAt(-950)).Contains(s.SegmentAt(-610)), "a section reaches the next signal");
        check(!s.Control.SectionAt(s.SegmentAt(-700)).Contains(s.SegmentAt(-500)), "a signal divides sections");
        check(s.Control.SectionAt(s.SegmentAt(800)).Contains(s.SegmentAt(990)) &&
            !s.Control.SectionAt(s.SegmentAt(800)).Contains(s.SegmentAt(1010)), "blocks are sections");

        var throat = s.Control.SectionAt(s.SegmentAt(-500));
        check(throat.Contains(s.SegmentAt(0)), "a section runs through a switch");
        s.Set(s.Entry, s.ExitLoop);
        throat = s.Control.SectionAt(s.SegmentAt(-500));
        check(!throat.Contains(s.SegmentAt(0)) && s.Control.RouteFrom(s.Entry.Id)!.Path.All(t => throat.Contains(t.SegmentId)),
            "and follows the switch when it is thrown");

        s.Control.MarkOccupied(throat, true);
        check(s.Shows(s.Entry) == "Stůj" && s.Control.Routes.Count == 1, "marking a section occupied holds the signal, not the route");
        s.Control.MarkOccupied(throat, false);
        check(s.Shows(s.Entry) != "Stůj" && s.Control.Routes.Count == 1, "marking it free keeps the route and clears the signal");

        var network = new TrackNetwork();
        void Lay(float from, float to)
        {
            var start = network.AnchorAt(new Vector2(from, 0), 1f);
            var end = network.AnchorAt(new Vector2(to, 0), 1f);
            network.Build(start, end, TrackPlanner.Plan(network, start, end).Curves, default);
        }
        Lay(0, 100);
        Lay(100, 200);
        Lay(200, 300);
        int middle = network.Find(new Vector2(150, 0), 1f)!.Value.SegmentId;
        check(network.StretchAt(middle).Count == 3, "track laid in several clicks is one piece");
        network.SetEquipment(network.StretchAt(middle), new TrackEquipment(Etcs: true));
        check(network.Segments.Values.All(x => x.Equipment.Etcs), "refitting covers the whole piece");
        network.Undo();
        check(network.Segments.Values.All(x => !x.Equipment.Etcs), "and is undone in one step");
        network.Remove(network.StretchAt(middle));
        check(network.Segments.Count == 0 && network.Nodes.Count == 0, "removing takes the whole piece");
    }

    private static void SetSpeeds(Action<bool, string> check)
    {
        TrackSignal SetSpeed(Station station, TrackSignal signal, int speed) => station.Network.PlaceSignal(
            station.Network.AnchorAt(station.Network.Nodes[signal.NodeId]), station.Network.HeadingOf(signal), signal.Type, speed);

        var s = new Station();
        s.Set(s.Entry, s.ExitMain);
        var entry = SetSpeed(s, s.Entry, 80);
        check(entry.Id == s.Entry.Id && s.Control.Routes.Count == 1, "changing a speed keeps the signal and its route");
        check(s.Shows(entry) == "Rychlost 80 km/h a opakování návěsti Výstraha", $"a signal shows the speed of its section ({s.Shows(entry)})");
        var distant = s.Place(-900, 0, East, SignalType.Distant);
        check(s.Shows(distant) == "Výstraha", "the distant already warns when the signal behind it is too near the next");
        SetSpeed(s, s.ExitMain, 60);
        s.Set(s.ExitMain, s.Block1);
        check(s.Shows(entry) == "Rychlost 80 km/h a opakování návěsti Očekávejte rychlost 60 km/h", "and so does the signal before");

        s = new Station();
        s.Set(s.Entry, s.ExitLoop);
        int curve = s.Control.AspectOf(s.Entry).Speed;
        SetSpeed(s, s.Entry, 120);
        check(curve < 120 && s.Control.AspectOf(s.Network.Signals[s.Entry.Id]).Speed == curve, "a tighter switch still slows it");
        s.Network.Undo();
        check(s.Network.Signals[s.Entry.Id].Speed == 0, "undo restores the speed");

        s = new Station();
        var board = s.Place(800, 0, East, SignalType.SpeedBoard);
        check(s.Shows(s.Block1) == "Opakování návěsti Výstraha" && !board.DividesTrack, "a speed board leaves blocks alone");
        check(!s.Control.Plan(s.ExitMain.Id, board.NodeId).IsValid, "no route ends at a speed board");
    }
}
