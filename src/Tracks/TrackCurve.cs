using Godot;

namespace Slopsim.Tracks;

/// <summary>
/// An exact straight or circular arc on the ground. Points are (world X, world Z),
/// headings are radians from +X towards +Z. Positive curvature bends right.
/// </summary>
public readonly record struct TrackCurve(Vector2 Start, float Heading, float Length, float Curvature)
{
    private const float StraightCurvature = 1e-6f;

    public bool IsStraight => Mathf.Abs(Curvature) < StraightCurvature;
    public float Radius => IsStraight ? float.PositiveInfinity : 1f / Mathf.Abs(Curvature);
    public Vector2 End => PointAt(Length);
    public float EndHeading => HeadingAt(Length);

    public static Vector2 Direction(float heading) => Vector2.FromAngle(heading);

    /// <summary>Points to the right of travel.</summary>
    public static Vector2 RightOf(float heading) => new(-Mathf.Sin(heading), Mathf.Cos(heading));

    public static TrackCurve Straight(Vector2 from, Vector2 to) =>
        new(from, (to - from).Angle(), from.DistanceTo(to), 0f);

    /// <summary>
    /// The one arc that leaves <paramref name="start"/> along <paramref name="heading"/> and
    /// reaches <paramref name="end"/>, or null if the end is not ahead.
    /// </summary>
    public static TrackCurve? Tangent(Vector2 start, float heading, Vector2 end)
    {
        var offset = end - start;
        float ahead = offset.Dot(Direction(heading));
        float side = offset.Dot(RightOf(heading));
        if (ahead <= 0.01f)
            return null;
        float curvature = 2f * side / offset.LengthSquared();
        if (Mathf.Abs(curvature) < StraightCurvature)
            return new TrackCurve(start, heading, ahead, 0f);
        return new TrackCurve(start, heading, 2f * Mathf.Atan2(side, ahead) / curvature, curvature);
    }

    public float HeadingAt(float distance) => Heading + Curvature * distance;

    public Vector2 PointAt(float distance)
    {
        // Chord form: stays accurate for very gentle curves.
        float half = Curvature * distance / 2f;
        float chord = Mathf.Abs(half) < 1e-4f ? distance : distance * Mathf.Sin(half) / half;
        return Start + Direction(Heading + half) * chord;
    }

    public TrackCurve Reversed() => new(End, EndHeading + Mathf.Pi, Length, -Curvature);

    public (TrackCurve First, TrackCurve Second) Split(float distance) => (
        this with { Length = distance },
        new TrackCurve(PointAt(distance), HeadingAt(distance), Length - distance, Curvature));

    /// <summary>The part between two distances.</summary>
    public TrackCurve Slice(float from, float to) =>
        new(PointAt(from), HeadingAt(from), to - from, Curvature);

    /// <summary>
    /// The curve running alongside, metres to the right. Null if it would lie beyond the arc's centre.
    /// </summary>
    public TrackCurve? Offset(float right)
    {
        float scale = 1f - Curvature * right;
        return scale <= 0.01f ? null
            : new TrackCurve(Start + RightOf(Heading) * right, Heading, Length * scale, Curvature / scale);
    }

    /// <summary>Distance along the curve of the point nearest to <paramref name="point"/>.</summary>
    public float ClosestDistance(Vector2 point)
    {
        if (IsStraight)
            return Mathf.Clamp((point - Start).Dot(Direction(Heading)), 0f, Length);

        var centre = Start + RightOf(Heading) / Curvature;
        float turned = (point - centre).Angle() - (Start - centre).Angle();
        float along = Mathf.PosMod(turned * Mathf.Sign(Curvature), Mathf.Tau) * Radius;
        if (along <= Length)
            return along;
        return point.DistanceSquaredTo(Start) < point.DistanceSquaredTo(End) ? 0f : Length;
    }

    /// <summary>Cheap test that never misses a curve within range.</summary>
    public bool MayBeWithin(Vector2 point, float range) =>
        point.DistanceTo(PointAt(Length / 2f)) <= Length / 2f + range;
}
