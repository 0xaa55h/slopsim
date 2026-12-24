using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Tracks;

/// <summary>
/// Masts in one line across the track, seen from one place along the segment that owns them.
/// Everything is in metres to the right of that segment. With a beam it is a gantry.
/// </summary>
/// <param name="Tension">Which end of the owner lies here if a wire ends and is kept taut: -1 the start, 1 the end, else 0.</param>
public sealed record WireSupport(float Along, IReadOnlyList<float> Feet, float BeamFrom, float BeamTo, int Tension)
{
    public bool HasBeam => BeamTo > BeamFrom;

    public bool IsSame(WireSupport other) => (Along, BeamFrom, BeamTo, Tension) == (other.Along, other.BeamFrom, other.BeamTo, other.Tension)
        && Feet.SequenceEqual(other.Feet);
}

/// <summary>Where a segment's wire is held. Holder is the metres to the right of the track to what holds the arm.</summary>
public readonly record struct WireHang(float Along, float Holder, bool IsFromBeam);

/// <summary>The catenary of one segment, with the masts that this segment owns.</summary>
/// <param name="IsCutAtStart">An insulator keeps voltage out of it there: it is neutral and the wire before it is not.</param>
public sealed record OverheadLine(
    TrackSegment Segment, float WireFrom, float WireTo, IReadOnlyList<WireSupport> Supports, IReadOnlyList<WireHang> Hangs,
    bool IsCutAtStart = false, bool IsCutAtEnd = false)
{
    /// <summary>Whether it would look the same.</summary>
    public bool IsSame(OverheadLine other) => ReferenceEquals(Segment, other.Segment)
        && (IsCutAtStart, IsCutAtEnd) == (other.IsCutAtStart, other.IsCutAtEnd) && WireFrom == other.WireFrom && WireTo == other.WireTo && Hangs.SequenceEqual(other.Hangs)
        && Supports.Count == other.Supports.Count && Supports.Zip(other.Supports).All(p => p.First.IsSame(p.Second));
}
