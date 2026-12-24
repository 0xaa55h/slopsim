using System;
using System.Collections.Generic;
using System.Linq;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>What the wire does for a train that wants to go along a way.</summary>
internal enum Supply { Works, Missing, StopsInNeutral }

/// <summary>
/// Tells where trains get power. An electric locomotive needs a wire with a voltage it is made for
/// above itself; the rest of its train may stand anywhere. It coasts through neutral sections with its
/// pantograph down as long as any part of it is under one. Diesel ones work everywhere.
/// </summary>
internal sealed class PowerSupply(Fleet fleet)
{
    // Metres that do not matter where a wire ends.
    private const float Tolerance = 0.05f;

    /// <summary>Places of a train's leading end, in metres, where none of its locomotives has power.</summary>
    /// <param name="IsNeutral">It is only because of a neutral section, so the train may coast.</param>
    public readonly record struct Gap(float From, float To, bool IsNeutral);

    private readonly record struct Span(float From, float To);

    /// <summary>Whether a train may be led over this segment: a locomotive of it works there, or it can coast.</summary>
    public bool MayUse(Train train, int segmentId) => CatenaryOf(segmentId) == Catenary.Neutral
        || train.Vehicles.Any(v => v.WorksUnder(CatenaryOf(segmentId)));

    /// <summary>Whether a vehicle of a train is a locomotive that works where it is now.</summary>
    public bool IsFed(Train train, int index)
    {
        var type = train.Vehicles[index];
        if (type.Supplies.Count == 0)
            return type.IsPowered;
        float before = 0f;
        for (int i = 0; i < index; i++)
            before += train.Vehicles[i].Length;
        Catenary At(float metres) => CatenaryOf(fleet.PlaceAt(train, before + metres).SegmentId);
        return type.WorksUnder(At(type.Length / 2f)) && At(0f) != Catenary.Neutral && At(type.Length) != Catenary.Neutral;
    }

    /// <summary>Power and pull of the locomotives that work where they are now.</summary>
    public (float Power, float Pull) Available(Train train)
    {
        float power = 0f, pull = 0f;
        for (int i = 0; i < train.Vehicles.Count; i++)
            if (train.Vehicles[i] is { IsPowered: true } type && IsFed(train, i))
                (power, pull) = (power + type.Power, pull + type.Pull);
        return (power, pull);
    }

    /// <summary>Whether a train has power along a path, or can coast where it has none.</summary>
    /// <param name="path">Starts with the segment under the leading end.</param>
    /// <param name="front">Metres along the first segment to the leading end.</param>
    /// <param name="stop">Metres along the last segment to where it stops.</param>
    /// <param name="reverses">It changes direction first.</param>
    public Supply Judge(Train train, IReadOnlyList<TrackTravel> path, float front, float stop, bool reverses)
    {
        if (train.Vehicles.Any(v => v.IsPowered && v.Supplies.Count == 0))
            return Supply.Works;
        if (train.Speed == 0f && Available(train).Power <= 0f)
            return Supply.Missing;
        float last = Math.Max(path.SkipLast(1).Sum(fleet.LengthOf) + stop, front + 3f * Tolerance);
        var result = Supply.Works;
        foreach (var gap in GapsOn(train, path, reverses))
        {
            if (Math.Min(gap.To, last) - Math.Max(gap.From, front) <= Tolerance)
                continue;
            if (!gap.IsNeutral)
                return Supply.Missing;
            if (gap.To > last)
                result = Supply.StopsInNeutral;
        }
        return result;
    }

    /// <summary>Neutral sections on and ahead of a train's way that it has to coast through, measured from its leading end.</summary>
    public IReadOnlyList<Gap> NeutralAhead(Train train, IReadOnlyList<TrackTravel> path)
    {
        if (train.Vehicles.Any(v => v.IsPowered && v.Supplies.Count == 0)
            || !train.Segments.Concat(path.Select(t => t.SegmentId)).Any(id => CatenaryOf(id) == Catenary.Neutral))
            return [];
        return GapsOn(train, path, false).Where(g => g.IsNeutral && g.To > train.Front)
            .Select(g => g with { From = g.From - train.Front, To = g.To - train.Front }).ToList();
    }

    /// <summary>Everywhere on a way that a train has no power, in metres from where its path begins.</summary>
    private List<Gap> GapsOn(Train train, IReadOnlyList<TrackTravel> path, bool reverses)
    {
        // Track from the train's end to the last segment.
        var pieces = new List<(Span Span, Catenary Catenary)>();
        float at = 0f;
        foreach (var step in reverses ? train.Steps.Skip(1) : train.Steps.SkipLast(1).Reverse())
        {
            float length = fleet.LengthOf(step.Travel);
            pieces.Add((new Span(at - length, at), CatenaryOf(step.Travel.SegmentId)));
            at -= length;
        }
        at = 0f;
        foreach (var travel in path)
        {
            float length = fleet.LengthOf(travel);
            pieces.Add((new Span(at, at + length), CatenaryOf(travel.SegmentId)));
            at += length;
        }

        // Every locomotive is somewhere else in the train. All of them must be without power at once.
        List<Span>? dark = null;
        var neutral = new List<Span>();
        float before = 0f;
        foreach (var type in train.Vehicles)
        {
            float half = type.Length / 2f, middle = before + half;
            before += type.Length;
            if (!type.IsPowered)
                continue;
            float behind = train.IsReversed != reverses ? train.Length - middle : middle;
            var under = Merge(pieces.Where(p => p.Catenary == Catenary.Neutral)
                .Select(p => new Span(p.Span.From + behind - half, p.Span.To + behind + half)));
            var dead = Merge(pieces.Where(p => p.Catenary != Catenary.Neutral && !type.WorksUnder(p.Catenary))
                .Select(p => new Span(p.Span.From + behind, p.Span.To + behind)).Concat(under));
            neutral.AddRange(under);
            dark = dark == null ? dead : Common(dark, dead);
        }
        return (dark ?? []).Select(d => new Gap(d.From, d.To, neutral.Any(n => n.From <= d.From + Tolerance && n.To >= d.To - Tolerance))).ToList();
    }

    private static List<Span> Merge(IEnumerable<Span> spans)
    {
        var merged = new List<Span>();
        foreach (var span in spans.OrderBy(s => s.From))
            if (merged.Count > 0 && span.From <= merged[^1].To + Tolerance)
                merged[^1] = merged[^1] with { To = Math.Max(merged[^1].To, span.To) };
            else
                merged.Add(span);
        return merged;
    }

    private static List<Span> Common(List<Span> first, List<Span> second) =>
        (from a in first from b in second select new Span(Math.Max(a.From, b.From), Math.Min(a.To, b.To)))
        .Where(s => s.To - s.From > Tolerance).OrderBy(s => s.From).ToList();

    /// <summary>The voltages that locomotives among these vehicles need, or null if one works without a wire or there is none.</summary>
    public static string? NeedOf(IEnumerable<VehicleType> vehicles)
    {
        var engines = vehicles.Where(v => v.IsPowered).ToList();
        return engines.Count == 0 || engines.Any(e => e.Supplies.Count == 0) ? null
            : string.Join(" nebo ", engines.SelectMany(e => e.Supplies).Distinct().Order().Select(s => s.Voltage()));
    }

    private Catenary CatenaryOf(int segmentId) => fleet.Network.Segments[segmentId].Equipment.Catenary;
}
