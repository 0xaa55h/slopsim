using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim;

/// <summary>
/// Leaves out what is too small to be made out. A film sees as far as the horizon, so there it depends
/// on where each thing is. The camera from above is equally far from everything, there it depends on the zoom.
/// </summary>
public static class Detail
{
    // Longer rows are divided, so that their far end can be left out while the near one is seen.
    private const float LongestRow = 150f;
    // From above things look as small as in a film from this many times less than the height of the view.
    private const float FromAbove = 1.2f;
    private static readonly StringName Group = "detail", From = "seen_from", To = "seen_to";

    // How everything is seen now, so that what is built later fits in.
    private static float _closeness;
    private static float _height;
    private static readonly HashSet<float> Limits = [];

    /// <summary>Shows it only within so many metres, measured to its middle.</summary>
    public static T Within<T>(T thing, float metres) where T : GeometryInstance3D => Mark(thing, 0f, metres);

    /// <summary>Shows it only from further away than so many metres.</summary>
    public static T Beyond<T>(T thing, float metres) where T : GeometryInstance3D => Mark(thing, metres, 0f);

    /// <summary>Things that are too low or too thin for a shadow that would be noticed.</summary>
    public static T Shadowless<T>(T thing) where T : GeometryInstance3D
    {
        thing.CastShadow = GeometryInstance3D.ShadowCastingSetting.Off;
        return thing;
    }

    /// <summary>Divides places along tracks that are near each other into rows short enough to be shown or left out as one.</summary>
    public static IEnumerable<List<Transform3D>> Rows(IReadOnlyList<(TrackCurve Curve, IEnumerable<(float Along, Transform3D Place)> Places)> tracks)
    {
        int count = Math.Max(1, tracks.Select(t => Mathf.CeilToInt(t.Curve.Length / LongestRow)).DefaultIfEmpty(1).Max());
        var rows = new List<Transform3D>[count];
        foreach (var (curve, places) in tracks)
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
        _closeness = isFilming ? closeness : 0f;
        ShowAll(tree);
    }

    /// <summary>Tells how many metres high the view from above is.</summary>
    public static void Zoom(SceneTree tree, float height)
    {
        bool isPassed = Limits.Any(l => height > l * FromAbove != _height > l * FromAbove);
        _height = height;
        if (isPassed && _closeness == 0f)
            ShowAll(tree);
    }

    private static void ShowAll(SceneTree tree)
    {
        foreach (var node in tree.GetNodesInGroup(Group))
            Show((GeometryInstance3D)node, (float)node.GetMeta(From), (float)node.GetMeta(To));
    }

    private static void Show(GeometryInstance3D thing, float from, float to)
    {
        thing.VisibilityRangeBegin = from * _closeness;
        thing.VisibilityRangeEnd = to * _closeness;
        thing.Visible = _closeness > 0f || (from == 0f || _height > from * FromAbove) && (to == 0f || _height <= to * FromAbove);
    }

    private static T Mark<T>(T thing, float from, float to) where T : GeometryInstance3D
    {
        thing.AddToGroup(Group);
        thing.SetMeta(From, from);
        thing.SetMeta(To, to);
        Limits.Add(Math.Max(from, to));
        Show(thing, from, to);
        return thing;
    }
}
