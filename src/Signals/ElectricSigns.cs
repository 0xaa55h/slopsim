using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Signals;

/// <summary>Signs for drivers of electric locomotives (SŽ D1, article 396).</summary>
public enum ElectricSignKind
{
    PrepareToLower,
    Lower,
    Raise,
    StartOfDc,
    StartOfAc,
    /// <summary>No track beyond a switch has a wire.</summary>
    NoWire,
    NoWireStraight,
    NoWireLeft,
    NoWireRight,
}

/// <summary>A blue diamond for trains with this heading.</summary>
/// <param name="Slot">Its place among the signs there, the highest first.</param>
public readonly record struct ElectricSign(ElectricSignKind Kind, Vector2 OnTrack, float Heading, int Slot = 0, int Slots = 1);

/// <summary>Works out which signs the catenary needs. They hang in it, above the middle of the track.</summary>
public static class ElectricSigns
{
    // From a joint, where a mast often stands, and from any other arm that holds the wire.
    private const float Clear = 1f;
    private const float SamePlace = 0.5f;

    /// <summary>Metres from the announcement of a lowered pantograph to its sign, where 0 is unrestricted speed.</summary>
    public static float WarningDistance(int lineSpeed) => lineSpeed switch { 0 or > 100 => 800f, > 60 => 600f, _ => 400f };

    /// <summary>The name of a sign and what it is for.</summary>
    public static string Describe(ElectricSign sign) => sign.Kind switch
    {
        ElectricSignKind.PrepareToLower => "Připravte se ke stažení sběrače: vpředu je neutrální úsek nebo konec troleje",
        ElectricSignKind.Lower => "Stáhněte sběrač: začíná neutrální úsek, vlak ho projede setrvačností",
        ElectricSignKind.Raise => "Zdvihněte sběrač: odsud je v troleji zase napětí",
        ElectricSignKind.StartOfDc => "Začátek stejnosměrné trakční soustavy: 3 kV",
        ElectricSignKind.StartOfAc => "Začátek jednofázové trakční soustavy: 25 kV",
        ElectricSignKind.NoWire => "Všechny koleje bez trakčního vedení: elektrická lokomotiva dál nesmí",
        ElectricSignKind.NoWireLeft => "Kolej ve směru doleva bez trakčního vedení: elektrická lokomotiva tam nesmí",
        ElectricSignKind.NoWireRight => "Kolej ve směru doprava bez trakčního vedení: elektrická lokomotiva tam nesmí",
        _ => "Kolej v přímém směru bez trakčního vedení: elektrická lokomotiva tam nesmí",
    };

    public static IReadOnlyList<ElectricSign> Plan(Interlocking interlocking, IReadOnlyDictionary<int, OverheadLine> overheads)
    {
        if (overheads.Count == 0)
            return [];
        var network = interlocking.Network;
        var signs = new List<ElectricSign>();

        Catenary WireOf(TrackTravel travel) => network.Segments[travel.SegmentId].Equipment.Catenary;
        float LengthOf(TrackTravel travel) => network.Segments[travel.SegmentId].Curve.Length;

        // Metres are along the travel. An arm in the way moves the sign back.
        ElectricSign? On(ElectricSignKind kind, TrackTravel travel, float along)
        {
            if (!overheads.TryGetValue(travel.SegmentId, out var line))
                return null;
            var curve = line.Segment.Curve;
            float Along(float metres) => travel.Forward ? metres : curve.Length - metres;
            foreach (float arm in line.Hangs.Select(h => Along(h.Along)).OrderDescending())
                if (Mathf.Abs(arm - along) < Clear)
                    along = arm - Clear;
            float first = Mathf.Min(Along(line.WireFrom), Along(line.WireTo)) + Clear, last = Mathf.Max(Along(line.WireFrom), Along(line.WireTo)) - Clear;
            float at = Along(first < last ? Mathf.Clamp(along, first, last) : (first + last) / 2f);
            return new ElectricSign(kind, curve.PointAt(at), curve.HeadingAt(at) + (travel.Forward ? 0f : Mathf.Pi));
        }
        void Add(ElectricSign? sign)
        {
            if (sign is { } known)
                signs.Add(known);
        }
        // Right before a joint, or beyond it if the wire only starts there.
        void AddAtEnd(ElectricSignKind kind, TrackTravel arrival, TrackTravel departure) =>
            Add(On(kind, arrival, LengthOf(arrival) - Clear) ?? On(kind, departure, Clear));

        // Back from the end of a segment, along every track that leads there under a live wire.
        void Announce(TrackTravel arrival, float metres)
        {
            var seen = new HashSet<TrackTravel>();
            var open = new Stack<(TrackTravel Travel, float Left)>([(arrival, metres)]);
            while (open.TryPop(out var step))
            {
                if (!WireOf(step.Travel).IsLive() || !seen.Add(step.Travel))
                    continue;
                float along = LengthOf(step.Travel) - step.Left;
                if (along >= 0f)
                    Add(On(ElectricSignKind.PrepareToLower, step.Travel, along));
                else
                    foreach (var before in network.Continuations(TrackNetwork.Reverse(step.Travel)))
                        open.Push((TrackNetwork.Reverse(before), -along));
            }
        }

        foreach (var node in network.Nodes.Values)
        {
            var around = network.SegmentsAt(node.Id);
            var wires = around.Select(s => s.Equipment.Catenary).ToHashSet();
            // Most joints lie between equal wires.
            if (wires.Count < 2)
                continue;
            var arrivals = around.SelectMany(s => new[] { (s.EndNode, new TrackTravel(s.Id, true)), (s.StartNode, new TrackTravel(s.Id, false)) })
                .Where(t => t.Item1 == node.Id).Select(t => t.Item2)
                .Select(t => (Travel: t, Onward: network.Continuations(t).ToList())).Where(t => t.Onward.Count > 0)
                .GroupBy(t => t.Onward[0]);
            foreach (var group in arrivals)
            {
                var from = group.Select(t => t.Travel).ToList();
                var onward = group.First().Onward;
                var live = from.Where(t => WireOf(t).IsLive()).ToList();
                var next = onward[0];

                if (onward.All(t => WireOf(t).IsLive()))
                {
                    if (from.Any(t => WireOf(t) == Catenary.Neutral))
                    {
                        AddAtEnd(ElectricSignKind.Raise, from[0], next);
                        AddAtEnd(WireOf(next) == Catenary.Dc3kV ? ElectricSignKind.StartOfDc : ElectricSignKind.StartOfAc, from[0], next);
                    }
                    else if (from.All(t => WireOf(t) == Catenary.None))
                        AddAtEnd(ElectricSignKind.Raise, from[0], next);
                    continue;
                }
                if (live.Count == 0)
                    continue;
                if (onward.Count == 1)
                    AddAtEnd(WireOf(next) == Catenary.Neutral ? ElectricSignKind.Lower : ElectricSignKind.NoWireStraight, live[0], next);
                else if (onward.All(t => !WireOf(t).IsLive()))
                    AddAtEnd(ElectricSignKind.NoWire, live[0], next);
                else
                {
                    var dark = onward.First(t => !WireOf(t).IsLive());
                    AddAtEnd(SideOf(network, dark, onward.First(t => t != dark)), live[0], next);
                    // The way on under the wire goes on, so nothing is announced.
                    continue;
                }
                foreach (var arrival in live)
                    Announce(arrival, WarningDistance(interlocking.LineSpeedOn(arrival)));
            }
        }

        // Signs that share a place go above each other.
        var arranged = new List<ElectricSign>();
        foreach (var sign in signs.OrderBy(s => s.Kind))
        {
            var here = arranged.Select((s, i) => (Sign: s, Index: i)).Where(s => s.Sign.OnTrack.DistanceTo(sign.OnTrack) < SamePlace
                && Mathf.Cos(s.Sign.Heading - sign.Heading) > 0f).ToList();
            if (here.Any(s => s.Sign.Kind == sign.Kind))
                continue;
            foreach (var (other, index) in here)
                arranged[index] = other with { Slots = here.Count + 1 };
            arranged.Add(sign with { Slot = here.Count, Slots = here.Count + 1 });
        }
        return arranged;
    }

    /// <summary>Which way a leg of a switch goes, beside the other one.</summary>
    private static ElectricSignKind SideOf(TrackNetwork network, TrackTravel leg, TrackTravel other)
    {
        float TurnOf(TrackTravel travel) => network.Segments[travel.SegmentId].Curve.Curvature * (travel.Forward ? 1f : -1f);
        float turn = TurnOf(leg), otherTurn = TurnOf(other);
        return Mathf.Abs(turn) < Mathf.Abs(otherTurn) - 1e-5f ? ElectricSignKind.NoWireStraight
            : turn > otherTurn ? ElectricSignKind.NoWireRight : ElectricSignKind.NoWireLeft;
    }
}
