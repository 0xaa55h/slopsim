using System;
using System.Collections.Generic;
using Godot;
using Slopsim.Tracks;

namespace Slopsim;

/// <summary>
/// Leaves out in a film what is too far away to be made out. A film sees as far as the horizon, while
/// the camera from above stands equally far from everything, so for that one nothing is left out.
/// </summary>
public static class Detail
{
    // Longer rows are divided, so that their far end can be left out while the near one is seen.
    private const float LongestRow = 150f;
    private static readonly StringName Group = "detail", From = "seen_from", To = "seen_to";

    /// <summary>Shows it in films only within so many metres, measured to its middle.</summary>
    public static T Within<T>(T thing, float metres) where T : GeometryInstance3D => Mark(thing, 0f, metres);

    /// <summary>Shows it only in films, and only from further away than so many metres.</summary>
    public static T Beyond<T>(T thing, float metres) where T : GeometryInstance3D
    {
        thing.Visible = false;
        return Mark(thing, metres, 0f);
    }

    /// <summary>Things that are too low or too thin for a shadow that would be noticed.</summary>
    public static T Shadowless<T>(T thing) where T : GeometryInstance3D
    {
        thing.CastShadow = GeometryInstance3D.ShadowCastingSetting.Off;
        return thing;
    }

    /// <summary>Divides places along a track into rows short enough to be shown or left out as one.</summary>
    public static IEnumerable<List<Transform3D>> Rows(TrackCurve curve, IEnumerable<(float Along, Transform3D Place)> places)
    {
        int count = Math.Max(1, Mathf.CeilToInt(curve.Length / LongestRow));
        var rows = new List<Transform3D>[count];
        foreach (var (along, place) in places)
            (rows[Math.Clamp((int)(along / curve.Length * count), 0, count - 1)] ??= []).Add(place);
        foreach (var row in rows)
            if (row != null)
                yield return row;
    }

    /// <summary>Begins or ends a film.</summary>
    /// <param name="closeness">How many times nearer things look than through the usual lens.</param>
    public static void Film(SceneTree tree, bool isFilming, float closeness = 1f)
    {
        foreach (var node in tree.GetNodesInGroup(Group))
        {
            var thing = (GeometryInstance3D)node;
            float from = (float)thing.GetMeta(From);
            thing.VisibilityRangeBegin = isFilming ? from * closeness : 0f;
            thing.VisibilityRangeEnd = isFilming ? (float)thing.GetMeta(To) * closeness : 0f;
            if (from > 0f)
                thing.Visible = isFilming;
        }
    }

    private static T Mark<T>(T thing, float from, float to) where T : GeometryInstance3D
    {
        thing.AddToGroup(Group);
        thing.SetMeta(From, from);
        thing.SetMeta(To, to);
        return thing;
    }
}
