using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>Where the leading end of a train that comes this way stops.</summary>
public readonly record struct StopPoint(TrackTravel Travel, Vector2 Point);

/// <summary>
/// Where a trip ends: at a joint with a signal or a track end, or at a place on the track, which
/// may differ for each direction. Places are kept as points, so they stay when track is divided.
/// </summary>
public sealed record Destination(int? NodeId, IReadOnlyList<StopPoint> Stops, int? PlatformNumber = null)
{
    /// <summary>The standing train to couple to. The stops are its two ends.</summary>
    public int? CoupleTo { get; init; }

    /// <summary>The station the platform belongs to.</summary>
    public int? StationId { get; init; }

    // A train may stop at either end of a platform or in its middle if it leaves at least this much free.
    private const float RoomToChoose = 20f;
    // Metres beyond a signal within which a train stops before it instead.
    private const float SignalSnap = 20f;
    private const float SameTrack = 0.5f;

    public static Destination Joint(int nodeId) => new(nodeId, []);

    public static Destination OnTrack(TrackNetwork network, TrackPosition place)
    {
        var point = network.Segments[place.SegmentId].Curve.PointAt(place.Distance);
        return new(null, [new(new(place.SegmentId, true), point), new(new(place.SegmentId, false), point)]);
    }

    /// <summary>
    /// A stop at the platform under a point, or beside a place on the track: the whole train at the
    /// end nearest to the point or in the middle, or the leading end at the platform's end if the
    /// train is longer. Null if there is no platform or no track along it.
    /// </summary>
    public static Destination? AtPlatform(TrackNetwork network, Vector2 point, TrackPosition? beside, float trainLength)
    {
        foreach (var platform in network.Platforms.Values)
            if (platform.Locate(point) is { } on)
                return on.Across > platform.WidthAt(on.Along) / 2f && AlongEdge(network, platform, true, on.Along, trainLength) is { } far
                    ? far : AlongEdge(network, platform, false, on.Along, trainLength);
        if (beside is not { } place)
            return null;
        var track = network.Segments[place.SegmentId].Curve.PointAt(place.Distance);
        foreach (var platform in network.Platforms.Values)
        {
            if (platform.Locate(track, platform.Edge + SameTrack) is not { } off)
                continue;
            bool isFar = Mathf.Abs(off.Across - platform.WidthAt(off.Along) - platform.Edge) < SameTrack;
            if (isFar || Mathf.Abs(off.Across + platform.Edge) < SameTrack)
                return AlongEdge(network, platform, isFar, off.Along, trainLength);
        }
        return null;
    }

    private static Destination? AlongEdge(TrackNetwork network, Platform platform, bool isFar, float along, float trainLength)
    {
        float half = trainLength / 2f;
        float middle = platform.Length / 2f;
        if (platform.Length - trainLength >= RoomToChoose)
            middle = new[] { middle, half, platform.Length - half }.MinBy(m => Mathf.Abs(m - along));
        var stops = new List<StopPoint>();
        foreach (int way in new[] { 1, -1 })
        {
            float front = Mathf.Clamp(middle + way * half, 0f, platform.Length);
            if (network.Find(platform.PointAt(front, isFar ? platform.WidthAt(front) + platform.Edge : -platform.Edge), SameTrack) is not { } place)
                continue;
            var (curve, at) = platform.CurveAt(front);
            var track = network.Segments[place.SegmentId].Curve;
            bool forward = way * Mathf.Cos(curve.HeadingAt(at) - track.HeadingAt(place.Distance)) > 0f;
            stops.Add(BeforeSignal(network, new TrackTravel(place.SegmentId, forward), place.Distance));
        }
        return stops.Count == 0 ? null : new(null, stops, platform.Number) { StationId = platform.StationId };
    }

    /// <summary>Moves a stop that is just beyond a main signal to before it.</summary>
    private static StopPoint BeforeSignal(TrackNetwork network, TrackTravel travel, float distance)
    {
        var curve = network.Segments[travel.SegmentId].Curve;
        if ((travel.Forward ? distance : curve.Length - distance) <= SignalSnap)
            foreach (var back in network.Continuations(TrackNetwork.Reverse(travel)))
                if (TrackNetwork.Reverse(back) is var before && network.SignalAtEnd(before) is { IsMain: true })
                    return new(before, curve.PointAt(travel.Forward ? 0f : curve.Length));
        return new(travel, curve.PointAt(distance));
    }
}
