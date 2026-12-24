using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>A straight way for people over the tracks, level with the rails.</summary>
public sealed record Crosswalk(int Id, Vector2 From, Vector2 To, StationStyle Style)
{
    public const float HalfWidth = 1.2f;
    /// <summary>Just under the top of the rails.</summary>
    public const float Top = 0.50f;

    // Two segments that meet right on the crosswalk are one track; at a switch they are further apart.
    private const float SameTrack = 0.05f;

    public float Length => From.DistanceTo(To);
    public Vector2 Direction => (To - From).Normalized();

    public Vector2 PointAt(float along) => From + Direction * along;

    public bool Contains(Vector2 point, float margin = 0f)
    {
        var away = point - From;
        float along = away.Dot(Direction);
        return along >= -margin && along <= Length + margin && Mathf.Abs(away.Cross(Direction)) <= HalfWidth + margin;
    }

    /// <summary>Where it meets the centre of each track, in order.</summary>
    public IReadOnlyList<TrackMeeting> Meetings(TrackNetwork network)
    {
        var found = new List<TrackMeeting>();
        var middle = PointAt(Length / 2f);
        foreach (var segment in network.Segments.Values)
        {
            var curve = segment.Curve;
            if (!curve.MayBeWithin(middle, Length / 2f + 1f))
                continue;
            float Side(float along)
            {
                float nearest = curve.ClosestDistance(PointAt(along));
                return (PointAt(along) - curve.PointAt(nearest)).Dot(TrackCurve.RightOf(curve.HeadingAt(nearest)));
            }
            int steps = Mathf.CeilToInt(Length);
            for (int i = 0; i < steps; i++)
            {
                float low = Length * i / steps, high = Length * (i + 1) / steps;
                float before = Side(low);
                if (before * Side(high) > 0f)
                    continue;
                for (int j = 0; j < 16; j++)
                {
                    float half = (low + high) / 2f;
                    if (before * Side(half) > 0f)
                        low = half;
                    else
                        high = half;
                }
                float along = (low + high) / 2f, at = curve.ClosestDistance(PointAt(along));
                // Otherwise it only crosses what would be the track, gone on beyond its end.
                if (curve.PointAt(at).DistanceTo(PointAt(along)) < 0.3f && !found.Any(m => Mathf.Abs(m.Along - along) < SameTrack))
                    found.Add(new TrackMeeting(along, Mathf.Abs(Direction.Cross(TrackCurve.Direction(curve.HeadingAt(at))))));
            }
        }
        return found.OrderBy(m => m.Along).ToList();
    }
}

/// <param name="Along">Metres along the crosswalk.</param>
/// <param name="Squareness">Sine of the angle between the two: 1 if square.</param>
public readonly record struct TrackMeeting(float Along, float Squareness);

/// <summary>A crosswalk to build, if there is no problem.</summary>
public sealed record CrosswalkPlan(Crosswalk Crosswalk, string? Problem, int Tracks)
{
    public bool IsValid => Problem == null;
}

public static class CrosswalkPlanner
{
    public const float MaxLength = 120f;
    // Beyond the outermost track, clear of trains.
    private const float LeastBeyond = 2.6f;
    private const float LeastApart = 3f;
    private const float LeastSquareness = 0.9f;

    /// <summary>Plans one square to the track nearest to its start, as far as the mouse.</summary>
    public static CrosswalkPlan Plan(TrackNetwork network, Vector2 start, float trackHeading, Vector2 mouse, StationStyle style)
    {
        var across = TrackCurve.RightOf(trackHeading);
        float reach = (mouse - start).Dot(across);
        if (reach < 0f)
            (across, reach) = (-across, -reach);
        var made = new Crosswalk(0, start, start + across * Mathf.Max(reach, 0.5f), style);
        var meetings = made.Meetings(network);
        CrosswalkPlan Refuse(string problem) => new(made, problem, meetings.Count);
        if (meetings.Count == 0)
            return Refuse("Táhni přes koleje");

        float before = Mathf.Max(0f, LeastBeyond - meetings[0].Along);
        float after = Mathf.Max(0f, LeastBeyond - (made.Length - meetings[^1].Along));
        made = made with { From = start - across * before, To = made.To + across * after };
        if (made.Length > MaxLength)
            return Refuse($"Nejvíc {MaxLength:0} m");
        meetings = made.Meetings(network);
        if (meetings.Any(m => m.Squareness < LeastSquareness))
            return Refuse("Některé koleje vedou moc šikmo");
        if (meetings.Zip(meetings.Skip(1)).Any(p => p.Second.Along - p.First.Along < LeastApart))
            return Refuse("Přes výhybku přechod nejde");
        // The outermost track may have a neighbour that only the longer one reaches.
        if (meetings[0].Along < 1.5f || made.Length - meetings[^1].Along < 1.5f)
            return Refuse("Musí končit mezi kolejemi");
        if (network.Obstacles.Any(o => o.HasPoint(made.From) || o.HasPoint(made.To)))
            return Refuse("Vede do kopce u tunelu");
        if (network.Buildings.Values.Any(b => b.Contains(made.From) || b.Contains(made.To)))
            return Refuse("Vede do budovy");
        for (float along = 0f; along <= made.Length; along += 0.5f)
            if (network.Crosswalks.Values.Any(c => c.Contains(made.PointAt(along), Crosswalk.HalfWidth + 0.1f)))
                return Refuse("Tady už přechod je");
        return new CrosswalkPlan(made, null, meetings.Count);
    }
}
