using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>3 kV and 25 kV are kept apart, and the signs that tell drivers so.</summary>
public static class ElectrificationTests
{
    private const float East = 0f;
    private const float West = Mathf.Pi;

    public static void Run(Action<bool, string> check)
    {
        Joining(check);
        Inserting(check);
        Changing(check);
        Signs(check);
        SignsAtSwitches(check);
    }

    private static void Joining(Action<bool, string> check)
    {
        var network = Line((400f, Catenary.Dc3kV), (100f, Catenary.Neutral), (400f, Catenary.Ac25kV));
        string? Join(float x, Catenary wire, float length = 200f)
        {
            var curve = new TrackCurve(new Vector2(x, 0), 0f, length, 0f);
            return Electrification.FindProblem(network, [new TrackJob(network.AnchorAt(curve.Start, 0.5f), TrackAnchor.Free(curve.End), [curve])], wire);
        }
        check(Join(900, Catenary.Dc3kV) != null && Join(200, Catenary.Ac25kV) != null, "track of the other voltage cannot be joined");
        check(Join(900, Catenary.Ac25kV) == null && Join(900, Catenary.None) == null && Join(200, Catenary.Neutral) == null, "the same, none or a neutral section can");
        check(Join(900, Catenary.Neutral, 40f) != null, "a neutral section must not be too short");
        check(Join(450, Catenary.None) == "V neutrálním úseku nesmí být výhybka", "nor have a switch");
        check(Join(400, Catenary.Dc3kV) == null, "one at its end is fine");
        check(Electrification.IsInsideNeutral(network, network.AnchorAt(new Vector2(450, 0), 0.5f))
            && !Electrification.IsInsideNeutral(network, network.AnchorAt(new Vector2(400, 0), 0.5f)), "its ends are not inside it");
        var platform = PlatformPlanner.Plan(network, new Vector2(380, 0), Vector2.Down, new Vector2(460, 0), new PlatformWish(StationStyle.Modern, false, null));
        check(!platform.IsValid && PlatformPlanner.Plan(network, new Vector2(280, 0), Vector2.Down, new Vector2(390, 0),
            new PlatformWish(StationStyle.Modern, false, null)).IsValid, $"platforms stay away from it: {platform.Problem}");
    }

    private static void Inserting(Action<bool, string> check)
    {
        var network = Line((600f, Catenary.Dc3kV));
        var neutral = new TrackEquipment(Catenary.Neutral);
        RefitPlan At(float x) => Electrification.Plan(network, network.Find(new Vector2(x, 0), 1f)!.Value, neutral);
        check(At(300) is { IsValid: true, Length: > 99f and < 101f }, "a neutral section is 100 m");
        check(At(20) is { IsValid: true, Parts: [{ From: 0f }] }, "at the end of a track it moves in");
        network.PlaceSignal(network.AnchorAt(new Vector2(300, 0), 1f), East, SignalType.Exit);
        check(!At(320).IsValid && !At(300).IsValid && At(420) is { IsValid: true, Parts: [{ From: > 59.9f }] }, "it keeps away from signals");
        network.Undo();
        network.PlaceSignal(network.AnchorAt(new Vector2(300, 0), 1f), East, SignalType.Distant);
        check(At(300) is { IsValid: true, Parts.Count: 2, Length: > 99f and < 101f }, "but not from those that never stop a train");
        network.Undo();

        network.Refit(At(300).Parts);
        var wires = Wires(network);
        check(wires.SequenceEqual([Catenary.Dc3kV, Catenary.Neutral, Catenary.Dc3kV]), "it is put into the track");
        network.Undo();
        check(Wires(network).SequenceEqual([Catenary.Dc3kV]), "and undone in one step");
        network = Line((600f, Catenary.None));
        check(!At(300).IsValid, "track without a wire has no use for it");
    }

    private static void Changing(Action<bool, string> check)
    {
        var network = Line((400f, Catenary.Dc3kV), (100f, Catenary.Neutral), (300f, Catenary.Dc3kV), (300f, Catenary.Dc3kV), (300f, Catenary.None));
        network.PlaceSignal(network.AnchorAt(new Vector2(800, 0), 1f), East, SignalType.Exit);
        RefitPlan At(float x, Catenary wire, bool etcs = false) =>
            Electrification.Plan(network, network.Find(new Vector2(x, 0), 1f)!.Value, new TrackEquipment(wire, etcs));

        network.Refit(At(600, Catenary.Ac25kV, true).Parts);
        check(Wires(network).SequenceEqual([Catenary.Dc3kV, Catenary.Neutral, Catenary.Ac25kV, Catenary.Ac25kV, Catenary.None]),
            "a new voltage spreads up to the neutral section, past signals");
        check(InOrder(network).Select(s => s.Equipment.Etcs).SequenceEqual([true, true, true, false, false]), "the rest is refitted up to the signal as ever");
        check(!At(450, Catenary.Dc3kV).IsValid && !At(450, Catenary.Ac25kV).IsValid && At(450, Catenary.None).IsValid,
            "between two voltages the neutral section cannot get either");
        network.Refit(At(1000, Catenary.None).Parts);
        network.Refit(At(600, Catenary.None).Parts);
        network.Refit(At(1200, Catenary.Dc3kV).Parts);
        check(Wires(network)[^1] == Catenary.Dc3kV && At(450, Catenary.Dc3kV).IsValid, "with one of them gone it can");
        network = Line((300f, Catenary.Dc3kV), (300f, Catenary.None), (300f, Catenary.Ac25kV));
        network.PlaceSignal(network.AnchorAt(new Vector2(300, 0), 1f), East, SignalType.Exit);
        network.PlaceSignal(network.AnchorAt(new Vector2(600, 0), 1f), East, SignalType.Exit);
        check(!At(450, Catenary.Dc3kV).IsValid && !At(450, Catenary.Ac25kV).IsValid && At(450, Catenary.Neutral).Problem != null, "a gap between two voltages stays one");
    }

    private static void Signs(Action<bool, string> check)
    {
        var network = Line((1200f, Catenary.Dc3kV), (100f, Catenary.Neutral), (1200f, Catenary.Ac25kV));
        var signs = Plan(network);
        IEnumerable<ElectricSign> Toward(float heading, ElectricSignKind kind) => signs.Where(s => s.Kind == kind && Mathf.Cos(s.Heading - heading) > 0f);
        bool IsAt(float heading, ElectricSignKind kind, float from, float to) =>
            Toward(heading, kind).ToList() is [var only] && only.OnTrack.X >= from && only.OnTrack.X <= to;
        check(IsAt(East, ElectricSignKind.Lower, 1199, 1201) && IsAt(West, ElectricSignKind.Lower, 1299, 1301), "both ways pantographs are lowered at its start");
        check(IsAt(East, ElectricSignKind.Raise, 1299, 1301) && IsAt(West, ElectricSignKind.Raise, 1199, 1201), "and raised at its end");
        check(IsAt(East, ElectricSignKind.StartOfAc, 1299, 1301) && IsAt(West, ElectricSignKind.StartOfDc, 1199, 1201), "where the other system begins");
        check(Toward(East, ElectricSignKind.Raise).Single() is { Slot: 0, Slots: 2 } && Toward(East, ElectricSignKind.StartOfAc).Single().Slot == 1, "that sign is the lower one");
        check(IsAt(East, ElectricSignKind.PrepareToLower, 397, 400) && IsAt(West, ElectricSignKind.PrepareToLower, 2100, 2103), "800 m before there is an announcement");
        check(signs.Count == 8, $"that is all: {signs.Count}");
        var arms = OverheadPlanner.Plan(network).Values.SelectMany(l => l.Hangs.Select(h => l.Segment.Curve.PointAt(h.Along))).ToList();
        check(signs.All(s => arms.All(a => a.DistanceTo(s.OnTrack) > 0.9f)), "none hangs in an arm of a mast");

        network.PlaceSignal(network.AnchorAt(new Vector2(100, 0), 1f), East, SignalType.SpeedBoard, 100);
        signs = Plan(network);
        check(IsAt(East, ElectricSignKind.PrepareToLower, 597, 600), "600 m where the line is slower");
        network.PlaceSignal(network.AnchorAt(new Vector2(100, 0), 1f), East, SignalType.SpeedBoard, 60);
        signs = Plan(network);
        check(IsAt(East, ElectricSignKind.PrepareToLower, 797, 800), "and 400 m on the slowest");

        signs = Plan(Line((300f, Catenary.Dc3kV), (100f, Catenary.Neutral), (300f, Catenary.Ac25kV)));
        check(signs.Count == 6 && signs.All(s => s.Kind != ElectricSignKind.PrepareToLower), "none where the track before is shorter than that");
        signs = Plan(Line((1000f, Catenary.Dc3kV), (300f, Catenary.None)));
        check(signs.Count == 3 && IsAt(East, ElectricSignKind.NoWireStraight, 996, 1000) && IsAt(West, ElectricSignKind.Raise, 996, 1000)
            && IsAt(East, ElectricSignKind.PrepareToLower, 193, 200), "the end of a wire has signs too");
        check(Plan(Line((1000f, Catenary.Dc3kV))).Count == 0, "but not the end of a track");
    }

    private static void SignsAtSwitches(Action<bool, string> check)
    {
        foreach (var (y, straight, branch, expected) in new (float, Catenary, Catenary, ElectricSignKind?)[]
        {
            (30, Catenary.Dc3kV, Catenary.None, ElectricSignKind.NoWireRight), (-30, Catenary.Dc3kV, Catenary.None, ElectricSignKind.NoWireLeft),
            (30, Catenary.None, Catenary.Dc3kV, ElectricSignKind.NoWireStraight), (30, Catenary.None, Catenary.None, ElectricSignKind.NoWire),
            (30, Catenary.Dc3kV, Catenary.Dc3kV, null),
        })
        {
            var network = Line((300f, Catenary.Dc3kV), (300f, straight));
            var (start, end) = (network.AnchorAt(new Vector2(300, 0), 1f), TrackAnchor.Free(new Vector2(450, y)));
            network.Build(start, end, TrackPlanner.Plan(network, start, end).Curves, new TrackEquipment(branch));
            var signs = Plan(network).Where(s => Mathf.Cos(s.Heading) > 0f).ToList();
            check(expected == null ? signs.Count == 0 : signs is [var only] && only.Kind == expected && only.OnTrack.X is > 295 and < 300,
                $"a switch to {straight} and {branch}: {string.Join(", ", signs.Select(s => $"{s.Kind} at {s.OnTrack.X:0}"))}");
        }
    }

    private static IReadOnlyList<ElectricSign> Plan(TrackNetwork network) => ElectricSigns.Plan(new Interlocking(network), OverheadPlanner.Plan(network));

    private static TrackNetwork Line(params (float Length, Catenary Wire)[] parts)
    {
        var network = new TrackNetwork();
        float from = 0f;
        foreach (var (length, wire) in parts)
        {
            var curve = new TrackCurve(new Vector2(from, 0), 0f, length, 0f);
            network.Build(network.AnchorAt(curve.Start, 0.1f), TrackAnchor.Free(curve.End), [curve], new TrackEquipment(wire));
            from += length;
        }
        return network;
    }

    private static IEnumerable<TrackSegment> InOrder(TrackNetwork network) => network.Segments.Values.OrderBy(s => s.Curve.PointAt(s.Curve.Length / 2f).X);

    private static List<Catenary> Wires(TrackNetwork network) => InOrder(network).Select(s => s.Equipment.Catenary).ToList();
}
