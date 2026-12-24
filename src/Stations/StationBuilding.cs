using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

public enum BuildingKind { Country, Town, Modern, SignalBox }

/// <summary>A building of a station.</summary>
/// <param name="Facing">The way its front looks, towards the tracks.</param>
public sealed record StationBuilding(int Id, BuildingKind Kind, Vector2 Place, float Facing, int StationId = 0)
{
    /// <summary>Metres along its front and from front to back, with everything that sticks out.</summary>
    public Vector2 Size => SizeOf(Kind);

    public static Vector2 SizeOf(BuildingKind kind) => kind switch
    {
        BuildingKind.Country => new(20f, 12f),
        BuildingKind.Town => new(46f, 17f),
        BuildingKind.Modern => new(38f, 17f),
        _ => new(7.5f, 6f),
    };

    public static string NameOf(BuildingKind kind) => kind switch
    {
        BuildingKind.Country => "Venkovské nádraží",
        BuildingKind.Town => "Městské nádraží",
        BuildingKind.Modern => "Moderní hala",
        _ => "Stavědlo",
    };

    private Vector2 Front => TrackCurve.Direction(Facing);
    /// <summary>Along the front, to the right of one who looks at it.</summary>
    private Vector2 Side => -TrackCurve.RightOf(Facing);

    /// <summary>Its frame in the world: X along the front, Z out of it.</summary>
    public Transform3D Frame => new(new Basis(TrackMesher.ToWorld(Side), Vector3.Up, TrackMesher.ToWorld(Front)), TrackMesher.ToWorld(Place));

    public bool Contains(Vector2 point, float margin = 0f)
    {
        var offset = point - Place;
        return Mathf.Abs(offset.Dot(Side)) <= Size.X / 2f + margin && Mathf.Abs(offset.Dot(Front)) <= Size.Y / 2f + margin;
    }

    /// <summary>Points all over it, at most this far apart.</summary>
    public IEnumerable<Vector2> Points(float step)
    {
        int along = Mathf.CeilToInt(Size.X / step), across = Mathf.CeilToInt(Size.Y / step);
        for (int i = 0; i <= along; i++)
            for (int j = 0; j <= across; j++)
                yield return Place + Side * Size.X * (i / (float)along - 0.5f) + Front * Size.Y * (j / (float)across - 0.5f);
    }
}

/// <summary>A building to put up, if there is no problem.</summary>
public sealed record BuildingPlan(StationBuilding Building, string? Problem)
{
    public bool IsValid => Problem == null;
}

/// <summary>Finds the place for a building near the mouse: behind a platform, or beside a track.</summary>
public static class BuildingPlanner
{
    // From the centre of a track, with room for masts and signals.
    private const float TrackClearance = 4.5f;
    private const float TrackRange = 60f;
    private const float PlatformRange = 14f;
    private const float Gap = 0.15f;
    private const float Step = 2f;

    /// <param name="quarters">How many times the player has turned it by 90 degrees.</param>
    public static BuildingPlan Plan(TrackNetwork network, Vector2 mouse, BuildingKind kind, int quarters)
    {
        float turned = quarters * Mathf.Pi / 2f;
        var size = StationBuilding.SizeOf(kind);
        // Half of what it takes up away from the track.
        float depth = (quarters % 2 == 0 ? size.Y : size.X) / 2f;
        var made = new StationBuilding(0, kind, mouse, Mathf.Pi / 2f + turned);
        if (BehindPlatform(network, mouse, depth) is var (place, facing))
            made = made with { Place = place, Facing = facing + turned };
        else if (network.Find(mouse, TrackRange) is { } near)
        {
            var curve = network.Segments[near.SegmentId].Curve;
            var foot = curve.PointAt(near.Distance);
            var right = TrackCurve.RightOf(curve.HeadingAt(near.Distance));
            var outward = (mouse - foot).Dot(right) >= 0f ? right : -right;
            // Beyond the end of a track the nearest point is not beside it.
            float away = Mathf.Max((mouse - foot).Dot(outward), depth + TrackClearance);
            var along = TrackCurve.Direction(curve.HeadingAt(near.Distance));
            made = made with { Place = foot + outward * away + along * (mouse - foot).Dot(along), Facing = (-outward).Angle() + turned };
        }
        made = made with { StationId = NamedStation.Near(network, [made.Place])?.Id ?? 0 };
        return new BuildingPlan(made, FindProblem(network, made));
    }

    private static (Vector2 Place, float Facing)? BehindPlatform(TrackNetwork network, Vector2 mouse, float depth)
    {
        foreach (var platform in network.Platforms.Values)
        {
            if (platform.Locate(mouse, PlatformRange + depth) is not { } at)
                continue;
            float along = Mathf.Clamp(at.Along, 0f, platform.Length), width = platform.WidthAt(along);
            if (at.Across < width / 2f || at.Across > width + depth + PlatformRange || platform.FarSide(network).HasTrack(along))
                continue;
            var back = platform.PointAt(along, width);
            var outward = (back - platform.PointAt(along, 0f)).Normalized();
            return (back + outward * (depth + Gap), (-outward).Angle());
        }
        return null;
    }

    private static string? FindProblem(TrackNetwork network, StationBuilding made)
    {
        float reach = made.Size.Length() / 2f;
        var tracks = network.Segments.Values.Select(s => s.Curve).Where(c => c.MayBeWithin(made.Place, reach + TrackClearance)).ToList();
        const float limit = TileGrid.HalfWorldSize;
        foreach (var point in made.Points(Step))
        {
            if (Mathf.Abs(point.X) > limit || Mathf.Abs(point.Y) > limit)
                return "Mimo mapu";
            if (network.Obstacles.Any(o => o.HasPoint(point)))
                return "Stojí v kopci u tunelu";
            if (tracks.Any(c => c.PointAt(c.ClosestDistance(point)).DistanceTo(point) < TrackClearance - 0.05f))
                return "Moc blízko koleje";
            if (network.Platforms.Values.Any(p => p.Locate(point) != null))
                return "Stojí na nástupišti";
            if (network.Crosswalks.Values.Any(c => c.Contains(point)))
                return "Stojí na přechodu";
        }
        // Either may be too small to have a point of the other one's.
        return network.Buildings.Values.Any(b => b.Points(Step).Any(p => made.Contains(p)) || made.Points(Step).Any(p => b.Contains(p)))
            ? "Tady už budova stojí" : null;
    }
}
