using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

public enum StationStyle
{
    /// <summary>Paved, 550 mm above the rails, with a yellow line and tactile strips.</summary>
    Modern,
    /// <summary>Gravel behind low concrete edges, 250 mm above the rails.</summary>
    Old,
}

/// <summary>
/// A platform beside a track. It keeps the shape of the track it was built along, so it stays as
/// it is when that track is divided or removed. Places on it are metres along the track and
/// metres across from the edge at that track.
/// </summary>
/// <param name="Path">The centre of the track, in the order it is walked along.</param>
/// <param name="Side">1 if the platform is to the right of the path, -1 to the left.</param>
/// <param name="Width">Where it is narrowest.</param>
/// <param name="Widths">Between tracks that are not quite parallel: its width at even steps from its start to its end.</param>
public sealed record Platform(
    int Id, int Number, IReadOnlyList<TrackCurve> Path, int Side, float Width, StationStyle Style, bool HasRoof,
    IReadOnlyList<float>? Widths = null, int StationId = 0)
{
    private const float ModernHeight = 0.55f;
    private const float OldHeight = 0.25f;
    private const float RampSlope = 0.125f;

    public float Length { get; } = Path.Sum(c => c.Length);

    /// <summary>From the centre of the track to the edge.</summary>
    public float Edge { get; } = EdgeBeside(Path);

    private readonly Rect2 _bounds = BoundsOf(Path, EdgeBeside(Path) + (Widths?.Max() ?? Width));

    /// <summary>Metres from one edge to the other at a place along it.</summary>
    public float WidthAt(float along)
    {
        if (Widths == null)
            return Width;
        float at = Mathf.Clamp(along / Length, 0f, 1f) * (Widths.Count - 1);
        int before = Mathf.Min((int)at, Widths.Count - 2);
        return Mathf.Lerp(Widths[before], Widths[before + 1], at - before);
    }

    /// <summary>Height of the surface where nothing lowers it.</summary>
    public float Top => TrackView.RailTop + (Style == StationStyle.Modern ? ModernHeight : OldHeight);

    /// <summary>Longer vehicles reach further out in curves.</summary>
    public static float EdgeBeside(IEnumerable<TrackCurve> path) => 1.67f + path.Max(c => Mathf.Abs(c.Curvature)) * 40f;

    private static Rect2 BoundsOf(IReadOnlyList<TrackCurve> path, float reach)
    {
        var bounds = new Rect2(path[0].Start, Vector2.Zero);
        foreach (var curve in path)
            for (int i = 0; i <= 10; i++)
                bounds = bounds.Expand(curve.PointAt(curve.Length * i / 10f));
        return bounds.Grow(reach + 1f);
    }

    /// <summary>The curve at a distance from the start of the platform, and the distance along that curve.</summary>
    public (TrackCurve Curve, float Along) CurveAt(float along)
    {
        foreach (var curve in Path)
        {
            if (along <= curve.Length)
                return (curve, along);
            along -= curve.Length;
        }
        return (Path[^1], Path[^1].Length + along);
    }

    public Vector2 PointAt(float along, float across)
    {
        var (curve, at) = CurveAt(along);
        return curve.PointAt(at) + TrackCurve.RightOf(curve.HeadingAt(at)) * Side * (Edge + across);
    }

    /// <summary>Where a point lies on the platform, or null if it is off it by more than the margin.</summary>
    public (float Along, float Across)? Locate(Vector2 point, float margin = 0f)
    {
        if (!_bounds.Grow(margin).HasPoint(point))
            return null;
        float before = 0f;
        foreach (var curve in Path)
        {
            float along = curve.ClosestDistance(point);
            float heading = curve.HeadingAt(along);
            var away = point - curve.PointAt(along);
            float across = away.Dot(TrackCurve.RightOf(heading)) * Side - Edge;
            if (Mathf.Abs(away.Dot(TrackCurve.Direction(heading))) <= margin + 0.02f && across >= -margin && across <= WidthAt(before + along) + margin)
                return (before + along, across);
            before += curve.Length;
        }
        return null;
    }

    /// <summary>Looks what there is along the far edge now. Tracks and buildings may have come or gone since it was built.</summary>
    public FarSide FarSide(TrackNetwork network)
    {
        const float step = 1f, buildingWithin = 1.5f;
        var bounds = _bounds.Grow(Edge);
        var tracks = network.Segments.Values.Select(s => s.Curve).Where(c => c.MayBeWithin(bounds.GetCenter(), bounds.Size.Length() / 2f)).ToList();
        int steps = Mathf.Max(1, Mathf.CeilToInt(Length / step));
        List<Vector2> Where(Func<Vector2, bool> holds)
        {
            var parts = new List<Vector2>();
            float? from = null;
            for (int i = 0; i <= steps; i++)
            {
                float along = Length * i / steps;
                bool isIn = holds(PointAt(along, WidthAt(along)));
                if (isIn)
                    from ??= along;
                if (from is { } start && (!isIn || i == steps))
                {
                    parts.Add(new Vector2(start, along));
                    from = null;
                }
            }
            return parts;
        }
        return new FarSide(
            Where(point => tracks.Any(c => Mathf.Abs(c.PointAt(c.ClosestDistance(point)).DistanceTo(point) - Edge) < Stations.FarSide.TrackWithin)),
            Where(point => network.Buildings.Values.Any(b => b.Contains(point, buildingWithin))));
    }

    /// <summary>The parts lowered to the level of the rails, where crosswalks lead over the platform.</summary>
    public IReadOnlyList<Vector2> DipsAt(IEnumerable<Crosswalk> crosswalks)
    {
        const float step = 0.25f;
        var dips = new List<Vector2>();
        foreach (var crosswalk in crosswalks)
        {
            var (from, to) = (float.PositiveInfinity, float.NegativeInfinity);
            for (float along = 0f; along <= crosswalk.Length; along += step)
                if (Locate(crosswalk.PointAt(along)) is { } place)
                    (from, to) = (Mathf.Min(from, place.Along), Mathf.Max(to, place.Along));
            if (to >= from)
                dips.Add(new Vector2(Mathf.Max(0f, from - Crosswalk.HalfWidth - 0.1f), Mathf.Min(Length, to + Crosswalk.HalfWidth + 0.1f)));
        }
        return dips.OrderBy(d => d.X).ToList();
    }

    /// <summary>How far a ramp reaches from a lowered part.</summary>
    public float RampLength => (Top - Crosswalk.Top) / RampSlope;

    public float HeightAt(float along, IReadOnlyList<Vector2> dips)
    {
        float height = Top;
        foreach (var dip in dips)
            height = Mathf.Min(height, Crosswalk.Top + Mathf.Max(0f, Mathf.Max(dip.X - along, along - dip.Y)) * RampSlope);
        return height;
    }
}

/// <summary>Parts of a platform's far edge, as metres from its start: those with a track beside, and those that lead to a building.</summary>
public sealed record FarSide(IReadOnlyList<Vector2> Tracks, IReadOnlyList<Vector2> Doors)
{
    /// <summary>How far a track may be from where trains would be right beside the edge.</summary>
    public const float TrackWithin = 0.5f;

    public static readonly FarSide Free = new([], []);

    public bool HasTrack(float along) => Tracks.Any(t => along >= t.X && along <= t.Y);
    public bool IsSame(FarSide other) => Tracks.SequenceEqual(other.Tracks) && Doors.SequenceEqual(other.Doors);
}

public static class Ground
{
    /// <summary>Height of what one stands on: a platform, or the ground.</summary>
    public static float HeightAt(TrackNetwork network, Vector2 point)
    {
        foreach (var platform in network.Platforms.Values)
            if (platform.Locate(point) is { } place)
                return platform.HeightAt(place.Along, platform.DipsAt(network.Crosswalks.Values));
        return 0f;
    }

    /// <summary>Metres from what one stands on up to a platform's roof, or null where there is none.</summary>
    public static float? RoomAt(TrackNetwork network, Vector2 point)
    {
        foreach (var platform in network.Platforms.Values)
            if (platform.Locate(point) is { } place && PlatformModel.RoofOver(platform, place.Along, place.Across) is { } roof)
                return roof - platform.HeightAt(place.Along, platform.DipsAt(network.Crosswalks.Values));
        return null;
    }
}
