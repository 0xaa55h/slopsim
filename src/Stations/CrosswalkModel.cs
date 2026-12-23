using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

public enum CrosswalkPart { Paving, Rubber, Warning }

/// <summary>
/// What there is to see of a crosswalk with the tracks and platforms as they are now: pieces
/// between the rails and beside them, and how far a ramp at each end reaches.
/// </summary>
public sealed record CrosswalkLayout(IReadOnlyList<(float From, float To, CrosswalkPart Part)> Pieces, float RampBefore, float RampAfter)
{
    private const float RailCentre = 0.75f;
    // Half a rail and the groove for the wheels.
    private const float RailGap = 0.115f;
    private const float RubberReach = 1.35f;
    private const float WarningFrom = 2.0f;
    private const float WarningTo = 2.4f;
    private const float LongestRamp = 2.5f;

    public bool IsSame(CrosswalkLayout other) =>
        RampBefore == other.RampBefore && RampAfter == other.RampAfter && Pieces.SequenceEqual(other.Pieces);

    public static CrosswalkLayout Of(TrackNetwork network, Crosswalk crosswalk)
    {
        var meetings = crosswalk.Meetings(network);
        bool IsOnPlatform(float along) => network.Platforms.Values.Any(p => p.Locate(crosswalk.PointAt(along)) != null);

        // Everything changes only at these places.
        var cuts = new List<float> { 0f, crosswalk.Length };
        foreach (var (along, squareness) in meetings)
            foreach (float away in new[] { RailCentre - RailGap, RailCentre + RailGap, RubberReach, WarningFrom, WarningTo })
                cuts.AddRange([along - away / squareness, along + away / squareness]);
        const float step = 0.25f;
        int steps = Mathf.CeilToInt(crosswalk.Length / step);
        for (int i = 0; i < steps; i++)
        {
            float low = crosswalk.Length * i / steps, high = crosswalk.Length * (i + 1) / steps;
            bool before = IsOnPlatform(low);
            if (before == IsOnPlatform(high))
                continue;
            for (int j = 0; j < 10; j++)
            {
                float half = (low + high) / 2f;
                if (IsOnPlatform(half) == before)
                    low = half;
                else
                    high = half;
            }
            cuts.Add((low + high) / 2f);
        }

        var pieces = new List<(float, float, CrosswalkPart)>();
        var sorted = cuts.Where(c => c >= 0f && c <= crosswalk.Length).Order().ToList();
        for (int i = 0; i + 1 < sorted.Count; i++)
        {
            var (from, to) = (sorted[i], sorted[i + 1]);
            float middle = (from + to) / 2f;
            float away = meetings.Count == 0 ? float.PositiveInfinity : meetings.Min(m => Mathf.Abs(middle - m.Along) * m.Squareness);
            if (to - from < 0.01f || Mathf.Abs(away - RailCentre) < RailGap || IsOnPlatform(middle))
                continue;
            bool isOutside = meetings.Count > 0 && (middle < meetings[0].Along || middle > meetings[^1].Along);
            pieces.Add((from, to, away < RubberReach ? CrosswalkPart.Rubber
                : isOutside && away > WarningFrom && away < WarningTo ? CrosswalkPart.Warning : CrosswalkPart.Paving));
        }

        float Ramp(Vector2 end, Vector2 outward)
        {
            if (network.Platforms.Values.Any(p => p.Locate(end, 0.1f) != null))
                return 0f;
            float reach = 0.25f;
            while (reach < LongestRamp && network.Find(end + outward * (reach + 0.25f), 1.5f) == null
                && !network.Platforms.Values.Any(p => p.Locate(end + outward * (reach + 0.25f)) != null))
                reach += 0.25f;
            return reach;
        }
        return new CrosswalkLayout(pieces, Ramp(crosswalk.From, -crosswalk.Direction), Ramp(crosswalk.To, crosswalk.Direction));
    }
}

/// <summary>Panels between the rails, after photographs: concrete slabs at an old station, rubber at a modern one.</summary>
public static class CrosswalkModel
{
    private static readonly Color Rubber = new(0.17f, 0.17f, 0.18f);
    private static readonly Color Paving = new(0.64f, 0.63f, 0.60f);
    private static readonly Color Line = new(0.90f, 0.90f, 0.88f);
    private static readonly Color Warning = new(0.95f, 0.80f, 0.10f);
    private static readonly Color OldSlab = new(0.50f, 0.45f, 0.37f);
    private static readonly Color OldPaving = new(0.60f, 0.53f, 0.42f);

    public static Mesh Build(Crosswalk crosswalk, CrosswalkLayout layout)
    {
        var model = new ModelBuilder();
        bool isOld = crosswalk.Style == StationStyle.Old;
        const float half = Crosswalk.HalfWidth, top = Crosswalk.Top;
        var ahead = TrackMesher.ToWorld(crosswalk.Direction);
        // X runs along the crosswalk, Z across it.
        var place = new Transform3D(new Basis(ahead, Vector3.Up, ahead.Cross(Vector3.Up)), TrackMesher.ToWorld(crosswalk.From));
        void Block(float from, float to, float left, float right, float height, Color color) =>
            model.Box(place * new Transform3D(Basis.Identity, new Vector3((from + to) / 2f, height / 2f, (left + right) / 2f)),
                new Vector3(to - from, height, right - left), color);

        foreach (var (from, to, part) in layout.Pieces)
        {
            if (isOld)
            {
                // Two rows of slabs, no two quite level.
                var color = part == CrosswalkPart.Rubber ? OldSlab : OldPaving;
                Block(from, to, -half, half, top - 0.03f, color.Darkened(0.35f));
                Block(from + 0.01f, to - 0.01f, -half, -0.02f, top, color);
                Block(from + 0.01f, to - 0.01f, 0.02f, half, top - 0.012f, color.Darkened(0.06f));
                continue;
            }
            Block(from, to, -half, half, top, part switch
            {
                CrosswalkPart.Rubber => Rubber, CrosswalkPart.Warning => Warning, _ => Paving,
            });
            // White lines along both sides, over the tracks only.
            if (part == CrosswalkPart.Rubber)
                foreach (int side in new[] { -1, 1 })
                    Block(from, to, side * (half - 0.09f) - 0.05f, side * (half - 0.09f) + 0.05f, top + 0.004f, Line);
        }

        foreach (var (end, way, reach) in new[] { (0f, -1f, layout.RampBefore), (crosswalk.Length, 1f, layout.RampAfter) })
        {
            if (reach <= 0f)
                continue;
            var color = isOld ? OldPaving : Paving;
            Vector3 At(float along, float up, float across) => place * new Vector3(end + way * along, up, across);
            model.Face(At(0f, top, -half), At(0f, top, half), At(reach, 0.02f, half), At(reach, 0.02f, -half), Vector3.Up, color);
            foreach (int side in new[] { -1, 1 })
                model.Face(At(0f, top, side * half), At(reach, 0.02f, side * half), At(reach, 0f, side * half), At(0f, 0f, side * half),
                    place.Basis.Z * side, color.Darkened(0.1f));
        }
        return model.Build();
    }
}
