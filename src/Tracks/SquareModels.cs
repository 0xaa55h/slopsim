using System;
using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Tracks;

/// <summary>
/// Draws all things that lie in one square of the map as one model, and builds it anew when one of
/// them changes. Every model costs the processor time in every frame, however small it is.
/// </summary>
internal sealed class SquareModels<T>(Node parent, Func<T, TrackSegment> segmentOf, Func<T, T, bool> isSame, Func<IReadOnlyList<T>, Node3D> build)
{
    // Larger ones are fewer, but more of what they hold is out of sight.
    private const float Side = 120f;

    private readonly Dictionary<Vector3I, (List<T> Things, Node3D Model)> _models = [];

    public void Show(IEnumerable<T> things)
    {
        var squares = things.OrderBy(t => segmentOf(t).Id).GroupBy(t => SquareOf(segmentOf(t))).ToDictionary(g => g.Key, g => g.ToList());
        foreach (var (square, (shown, model)) in _models.ToList())
        {
            if (squares.TryGetValue(square, out var now) && now.Count == shown.Count && now.Zip(shown).All(p => isSame(p.First, p.Second)))
                continue;
            model.QueueFree();
            _models.Remove(square);
        }
        foreach (var (square, inside) in squares)
        {
            if (_models.ContainsKey(square))
                continue;
            var model = build(inside);
            parent.AddChild(model);
            _models[square] = (inside, model);
        }
    }

    /// <summary>The square of its middle. What is longer than a square has a model of its own.</summary>
    private static Vector3I SquareOf(TrackSegment segment)
    {
        var curve = segment.Curve;
        if (curve.Length > Side)
            return new Vector3I(0, 0, segment.Id);
        var square = (curve.PointAt(curve.Length / 2f) / Side).Floor();
        return new Vector3I((int)square.X, (int)square.Y, -1);
    }
}
