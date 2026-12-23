using System;
using System.Collections.Generic;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Map;

/// <summary>A double-track tunnel at the map's edge. The heading points out of it, into the map.</summary>
public sealed record Tunnel(Vector2 Portal, float Heading)
{
    public const float TrackSpacing = 5f;
    /// <summary>From the map's edge to the portal.</summary>
    public const float HillLength = 40f;
    public const float HillHalfWidth = 20f;
    private const float TrackInside = 15f;
    private const float TrackOutside = 30f;

    /// <summary>The two tracks, from inside the hill to a little way out of it.</summary>
    public IEnumerable<TrackCurve> Tracks()
    {
        foreach (float side in new[] { -0.5f, 0.5f })
        {
            var start = Portal - TrackCurve.Direction(Heading) * TrackInside + TrackCurve.RightOf(Heading) * side * TrackSpacing;
            yield return new TrackCurve(start, Heading, TrackInside + TrackOutside, 0f);
        }
    }

    /// <summary>The ground the hill stands on.</summary>
    public Rect2 Hill()
    {
        var back = Portal - TrackCurve.Direction(Heading) * HillLength;
        var side = TrackCurve.RightOf(Heading) * HillHalfWidth;
        return new Rect2(back - side, Vector2.Zero).Expand(back + side).Expand(Portal - side).Expand(Portal + side);
    }
}

public static class MapTunnels
{
    private const float MaxSideways = 1200f;

    /// <summary>Two tunnels on opposite edges, always the same ones for a seed.</summary>
    public static IReadOnlyList<Tunnel> Generate(int seed)
    {
        var random = new Random(seed);
        bool northSouth = random.Next(2) == 1;
        const float distance = TileGrid.HalfWorldSize - Tunnel.HillLength;

        Tunnel At(float heading)
        {
            float sideways = Mathf.Round((random.NextSingle() * 2f - 1f) * MaxSideways);
            return new Tunnel(TrackCurve.Direction(heading) * -distance + TrackCurve.RightOf(heading) * sideways, heading);
        }
        float first = northSouth ? Mathf.Pi / 2f : 0f;
        return [At(first), At(first + Mathf.Pi)];
    }
}
