using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>
/// A platform to look at. The modern one is made after a photograph of Brno main station, the old
/// one after one of a country station with gravel platforms.
/// </summary>
public partial class PlatformModel : Node3D
{
    // What lies across a modern platform from each edge along a track.
    private const float CopingWidth = 0.35f;
    private const float TactileWidth = 0.40f;
    private const float LineWidth = 0.12f;
    private const float CopingDepth = 0.14f;
    private const float OldCoping = 0.42f;
    private const float OldSlope = 0.6f;

    private const float PillarSpacing = 9f;
    private const float RoofInset = 0.3f;
    private const float RoofLow = 3.25f;
    private const float RoofMost = 4.0f;
    private const float RoofPiece = 1.25f;
    // The roof starts this far from the ends.
    private const float RoofFrom = 3f;
    // Height of a name board for its width.
    private const float BoardShape = 0.30f;

    private static readonly StandardMaterial3D Paving = Textured("paving", 1.6f);
    private static readonly StandardMaterial3D Gravel = Textured("gravel", 4f);
    private static readonly StandardMaterial3D Coping = Plain(0.80f, 0.79f, 0.75f);
    private static readonly StandardMaterial3D Tactile = Plain(0.68f, 0.67f, 0.63f);
    private static readonly StandardMaterial3D YellowLine = Plain(0.96f, 0.80f, 0.08f);
    private static readonly StandardMaterial3D Wall = Plain(0.60f, 0.59f, 0.56f);
    private static readonly StandardMaterial3D OldEdge = Plain(0.56f, 0.51f, 0.43f);
    private static readonly StandardMaterial3D OldWall = Plain(0.36f, 0.33f, 0.28f);

    private static readonly Color Dark = new(0.15f, 0.16f, 0.18f);
    private static readonly Color Steel = new(0.62f, 0.64f, 0.66f);
    private static readonly Color Sheet = new(0.80f, 0.80f, 0.77f);
    private static readonly Color Blue = new(0.12f, 0.23f, 0.47f);
    private static readonly Color White = new(0.92f, 0.93f, 0.94f);
    private static readonly Color Lit = new(1f, 0.98f, 0.90f);
    private static readonly Color Screen = new(0.30f, 0.45f, 0.85f);
    private static readonly Color Yellow = new(0.95f, 0.82f, 0.08f);
    private static readonly Color Wood = new(0.50f, 0.33f, 0.19f);
    private static readonly Color Joint = new(0.42f, 0.41f, 0.39f);
    private static readonly Color OldJoint = new(0.33f, 0.29f, 0.23f);
    private static readonly Color Grass = new(0.24f, 0.40f, 0.12f);
    private static readonly Color Rust = new(0.42f, 0.24f, 0.15f);

    private readonly Platform _platform;
    private readonly IReadOnlyList<Vector2> _dips;
    private readonly FarSide _far;
    private readonly string _station;
    private readonly LongMesh _strips = new();
    private readonly ModelBuilder _parts = new();
    private readonly Random _random;

    private float Length => _platform.Length;
    /// <summary>Metres across at a place along the platform.</summary>
    private delegate float Line(float along);

    /// <param name="station">The name on its signs.</param>
    public PlatformModel(Platform platform, IReadOnlyList<Vector2> dips, FarSide far, string station)
    {
        (_platform, _dips, _far, _station) = (platform, dips, far, station);
        _random = new Random(platform.Id);
        Name = $"Platform{platform.Id}";
        if (platform.Style == StationStyle.Modern)
            BuildModern();
        else
            BuildOld();
        AddChild(new MeshInstance3D { Mesh = _strips.Build() });
        AddChild(new MeshInstance3D { Mesh = _parts.Build() });
    }

    // Godot needs one without parameters.
    public PlatformModel() : this(new Platform(0, 1, [new TrackCurve(Vector2.Zero, 0f, 20f, 0f)], 1, 4f, StationStyle.Modern, false), [], FarSide.Free, "")
    {
    }

    private float WidthAt(float along) => _platform.WidthAt(along);
    private float MiddleAt(float along) => _platform.WidthAt(along) / 2f;

    /// <summary>Where furniture stands: in the middle between two tracks, otherwise along the back.</summary>
    private float Behind(float along, float fromBack) => _far.HasTrack(along) ? MiddleAt(along) : WidthAt(along) - fromBack;

    private static Line Near(float across) => _ => across;
    private Line Far(float across) => along => WidthAt(along) - across;

    /// <summary>The platform cut where a track along its far edge begins or ends.</summary>
    private IEnumerable<(List<float> Stations, bool HasTrack)> Parts(List<float> stations)
    {
        var cuts = _far.Tracks.SelectMany(t => new[] { t.X, t.Y }).Prepend(0f).Append(Length).Distinct().Order().ToList();
        foreach (var (from, to) in cuts.Zip(cuts.Skip(1)))
            if (to - from > 0.01f)
                yield return ([from, .. stations.Where(s => s > from + 0.005f && s < to - 0.005f), to], _far.HasTrack((from + to) / 2f));
    }

    private float HeightAt(float along) => _platform.HeightAt(along, _dips);

    private bool IsLowered(float along, float margin = 0f) =>
        _dips.Any(d => along > d.X - _platform.RampLength - margin && along < d.Y + _platform.RampLength + margin);

    private Vector3 At(float along, float across, float up) => TrackMesher.ToWorld(_platform.PointAt(along, across), up);

    /// <summary>A frame standing on a place: X points away from the track, Y up.</summary>
    private Transform3D FrameAt(float along, float across, float up)
    {
        var (curve, at) = _platform.CurveAt(along);
        var outward = TrackMesher.ToWorld(TrackCurve.RightOf(curve.HeadingAt(at)) * _platform.Side);
        return new Transform3D(new Basis(outward, Vector3.Up, outward.Cross(Vector3.Up)), At(along, across, up));
    }

    private static Transform3D Moved(Transform3D frame, float x, float y, float z) => frame.TranslatedLocal(new Vector3(x, y, z));

    private void Bar(Transform3D frame, Vector3 from, Vector3 to, float thickness, Color color) =>
        _parts.Bar(frame * from, frame * to, thickness, color);

    /// <summary>Distances along the platform where the shape bends, with steps no longer than given in curves.</summary>
    private List<float> Stations(float from, float to, float most, bool withRamps)
    {
        var stations = new List<float> { from, to };
        float before = 0f;
        foreach (var curve in _platform.Path)
        {
            int steps = Mathf.Max(1, Mathf.CeilToInt(curve.Length / (curve.IsStraight && withRamps ? 1000f : most)));
            for (int i = 0; i <= steps; i++)
                stations.Add(before + curve.Length * i / steps);
            before += curve.Length;
        }
        if (withRamps && _platform.Widths is { } widths)
            stations.AddRange(widths.Select((_, i) => Length * i / (widths.Count - 1)));
        if (withRamps)
            foreach (var dip in _dips)
                stations.AddRange([dip.X - _platform.RampLength, dip.X, dip.Y, dip.Y + _platform.RampLength]);
        // Two dips near each other meet halfway up.
        if (withRamps)
            stations.AddRange(_dips.Zip(_dips.Skip(1)).Select(p => (p.First.Y + p.Second.X) / 2f));
        stations.Sort();
        var kept = new List<float>();
        foreach (float station in stations)
            if (station >= from && station <= to && (kept.Count == 0 || station - kept[^1] > 0.005f))
                kept.Add(station);
        return kept;
    }

    /// <summary>
    /// A strip all along the platform between two lines, each given by metres across and metres
    /// below the surface; null is the ground.
    /// </summary>
    private void Strip(Material material, List<float> stations, Line acrossA, float? belowA, Line acrossB, float? belowB, Vector2 outward)
    {
        for (int i = 0; i + 1 < stations.Count; i++)
        {
            float from = stations[i], to = stations[i + 1];
            float start = acrossA(from);
            float width = new Vector2(acrossB(from) - start, (belowA ?? _platform.Top) - (belowB ?? _platform.Top)).Length();
            Vector3 Point(float along, Line across, float? below) => At(along, across(along), below is { } depth ? HeightAt(along) - depth : 0f);
            var frame = FrameAt(from, 0f, 0f);
            _strips.Face(material, Point(from, acrossA, belowA), Point(to, acrossA, belowA), Point(to, acrossB, belowB), Point(from, acrossB, belowB),
                new Vector2(from, start), new Vector2(to, start + width), frame.Basis * new Vector3(outward.X, outward.Y, 0f));
        }
    }

    private void EndWalls(Material material, float inset)
    {
        foreach (bool end in new[] { false, true })
        {
            float along = end ? Length : 0f;
            float from = inset, to = WidthAt(along) - (_far.HasTrack(along) ? inset : 0f);
            var (curve, at) = _platform.CurveAt(along);
            var outward = TrackMesher.ToWorld(TrackCurve.Direction(curve.HeadingAt(at))) * (end ? 1f : -1f);
            _strips.Face(material, At(along, from, 0f), At(along, to, 0f), At(along, to, HeightAt(along)), At(along, from, HeightAt(along)),
                Vector2.Zero, new Vector2(to - from, HeightAt(along)), outward);
        }
    }

    private void BuildModern()
    {
        var stations = Stations(0f, Length, 3f, true);
        float inner = CopingWidth + TactileWidth + LineWidth;
        // Mirrored if there is a track on the other side too.
        void Edge(List<float> stations, Func<float, Line> across, float outward)
        {
            Strip(Coping, stations, across(0f), 0f, across(CopingWidth), 0f, Vector2.Down);
            Strip(Coping, stations, across(0f), 0f, across(0f), CopingDepth, new Vector2(outward, 0f));
            Strip(Coping, stations, across(0f), CopingDepth, across(0.12f), CopingDepth, Vector2.Up);
            Strip(Wall, stations, across(0.12f), CopingDepth, across(0.12f), null, new Vector2(outward, 0f));
            for (float at = CopingWidth; at < CopingWidth + TactileWidth - 0.01f; at += 0.1f)
            {
                Strip(Coping, stations, across(at), 0f, across(at + 0.06f), 0f, Vector2.Down);
                Strip(Tactile, stations, across(at + 0.06f), 0f, across(at + 0.1f), 0f, Vector2.Down);
            }
            Strip(YellowLine, stations, across(inner - LineWidth), 0f, across(inner), 0f, Vector2.Down);
            // Joints between the wall's blocks.
            foreach (float along in TrackMesher.Spread(Length, 2f).Where(a => a >= stations[0] && a <= stations[^1]))
            {
                float height = HeightAt(along) - CopingDepth;
                _parts.Box(Moved(FrameAt(along, across(0.12f)(along), 0f), 0f, height / 2f, 0f), new Vector3(0.03f, height, 0.05f), Joint);
            }
        }

        Edge(stations, Near, -1f);
        foreach (var (part, hasTrack) in Parts(stations))
        {
            if (hasTrack)
            {
                Edge(part, Far, 1f);
            }
            else
            {
                Strip(Wall, part, Far(0f), 0f, Far(0f), null, new Vector2(1f, 0f));
                float from = part[0], length = part[^1] - from;
                Railing(Enumerable.Range(0, Mathf.CeilToInt(length / 2f) + 1).Select(i => from + length * i / Mathf.CeilToInt(length / 2f))
                    .Select(a => (a, WidthAt(a) - 0.08f)).ToList(), true);
            }
            Strip(Paving, part, Near(inner), 0f, Far(hasTrack ? inner : 0f), 0f, Vector2.Down);
        }
        EndWalls(Wall, 0.12f);

        foreach (float along in new[] { 0.08f, Length - 0.08f })
            if (!IsLowered(along))
                Railing([(along, 0.95f), (along, MiddleAt(along)), (along, WidthAt(along) - (_far.HasTrack(along) ? 0.95f : 0.08f))], false);

        if (_platform.HasRoof && Length > 2f * RoofFrom + PillarSpacing)
            BuildRoof();
        else
            FurnishOpen();
        if (!IsLowered(Length * 0.3f, 1f))
            GritBin(Length * 0.3f);
    }

    /// <summary>Posts with two rails, left out where people cross.</summary>
    /// <param name="hasDoors">It runs along the back, where buildings may open onto the platform.</param>
    private void Railing(IReadOnlyList<(float Along, float Across)> posts, bool hasDoors)
    {
        bool IsOpen(float along) => _dips.Any(d => along > d.X - 0.2f && along < d.Y + 0.2f)
            || hasDoors && _far.Doors.Any(d => along > d.X && along < d.Y);
        for (int i = 0; i < posts.Count; i++)
        {
            var (along, across) = posts[i];
            if (IsOpen(along))
                continue;
            float foot = HeightAt(along);
            _parts.Bar(At(along, across, foot), At(along, across, foot + 1.1f), 0.05f, Steel);
            if (i + 1 == posts.Count || IsOpen(posts[i + 1].Along))
                continue;
            var (next, nextAcross) = posts[i + 1];
            foreach (float up in new[] { 0.55f, 1.1f })
                _parts.Bar(At(along, across, foot + up), At(next, nextAcross, HeightAt(next) + up), 0.05f, Steel);
        }
    }

    private static float RoofEdge(float middle) => Mathf.Min(RoofMost, RoofLow + (middle - RoofInset) * 0.28f);

    /// <summary>Height above the ground that is free below a platform's roof and its beams, or null if no roof is there.</summary>
    public static float? RoofOver(Platform platform, float along, float across)
    {
        const float margin = 1f, beams = 0.55f;
        if (!platform.HasRoof || platform.Length <= 2f * RoofFrom + PillarSpacing
            || along < RoofFrom - margin || along > platform.Length - RoofFrom + margin)
            return null;
        float middle = platform.WidthAt(along) / 2f;
        return platform.Top + Mathf.Lerp(RoofLow, RoofEdge(middle), Mathf.Clamp(Mathf.Abs(across - middle) / (middle - RoofInset), 0f, 1f)) - beams;
    }

    private void BuildRoof()
    {
        const float thickness = 0.07f;
        float from = RoofFrom, to = Length - RoofFrom;
        var stations = Stations(from, to, RoofPiece, false);
        float top = _platform.Top;
        foreach (int way in new[] { -1, 1 })
        {
            float Outer(float along) => MiddleAt(along) + way * (MiddleAt(along) - RoofInset);
            for (int i = 0; i + 1 < stations.Count; i++)
            {
                var (a, b) = (stations[i], stations[i + 1]);
                float middleA = MiddleAt(a), middleB = MiddleAt(b), outerA = Outer(a), outerB = Outer(b);
                float edgeA = top + RoofEdge(middleA), edgeB = top + RoofEdge(middleB);
                // Corrugated sheets, seen from afar as light and darker stripes.
                var color = i % 2 == 0 ? Sheet : Sheet.Darkened(0.10f);
                foreach (var (lift, up, tone) in new[] { (thickness, 1f, color), (0f, -1f, color.Darkened(0.12f)) })
                    _parts.Face(At(a, middleA, top + RoofLow + lift), At(b, middleB, top + RoofLow + lift), At(b, outerB, edgeB + lift),
                        At(a, outerA, edgeA + lift), Vector3.Up * up, tone);
                _parts.Face(At(a, outerA, edgeA), At(b, outerB, edgeB), At(b, outerB, edgeB + thickness),
                    At(a, outerA, edgeA + thickness), FrameAt(a, 0f, 0f).Basis.X * way, Steel);
                // Beams along the roof.
                _parts.Bar(At(a, Mathf.Lerp(middleA, outerA, 0.6f), Mathf.Lerp(top + RoofLow, edgeA, 0.6f) - 0.05f),
                    At(b, Mathf.Lerp(middleB, outerB, 0.6f), Mathf.Lerp(top + RoofLow, edgeB, 0.6f) - 0.05f), 0.10f, Dark);
                if (way > 0)
                    _parts.Bar(At(a, middleA, top + RoofLow), At(b, middleB, top + RoofLow), 0.16f, Steel);
            }
            foreach (float end in new[] { from, to })
                _parts.Bar(At(end, MiddleAt(end), top + RoofLow + 0.03f), At(end, Outer(end), top + RoofEdge(MiddleAt(end)) + 0.03f), 0.10f, Steel);
        }

        var pillars = TrackMesher.Spread(to - from, PillarSpacing).Select(a => ClearOfPeople(from + a)).ToList();
        for (int i = 0; i < pillars.Count; i++)
        {
            float along = pillars[i], foot = HeightAt(along), middle = MiddleAt(along), edge = RoofEdge(middle);
            var frame = FrameAt(along, middle, 0f);
            _parts.Box(Moved(frame, 0f, (foot + top + RoofLow) / 2f, 0f), new Vector3(0.20f, top + RoofLow - foot, 0.26f), Dark);
            _parts.Box(Moved(frame, 0f, foot + 0.08f, 0f), new Vector3(0.36f, 0.16f, 0.42f), Dark);
            foreach (int way in new[] { -1, 1 })
            {
                float reach = way * (middle - RoofInset - 0.25f);
                Bar(frame, new Vector3(0f, top + RoofLow - 0.35f, 0f), new Vector3(reach, top + edge - 0.12f, 0f), 0.14f, Dark);
                // Lamps halfway to the next pillar.
                if (i + 1 < pillars.Count)
                    Lamp((along + pillars[i + 1]) / 2f, middle + way * (middle - RoofInset) * 0.35f, top + Mathf.Lerp(RoofLow, edge, 0.35f) - 0.04f);
            }
            // To be read from the trains.
            if (i % 3 == 1 && i + 1 < pillars.Count)
            {
                float between = (along + pillars[i + 1]) / 2f;
                var hung = FrameAt(between, MiddleAt(between), 0f);
                NameBoard(hung, top + 2.55f, 2.4f, Mathf.Pi / 2f);
                foreach (float at in new[] { -0.9f, 0.9f })
                    Bar(hung, new Vector3(0f, top + 2.85f, at), new Vector3(0f, top + RoofLow, at), 0.04f, Dark);
            }
            if (i % 2 == 0)
                Sector(frame, foot, top, (char)('A' + Math.Min(i / 2, 25)));
            else if (i % 4 == 1 && 2f * middle >= 4.5f)
                Departures(along, top);
            if (i % 2 == 1 && !IsLowered(along - 2.2f, 1.2f) && along > 5f)
                Bench(along - 2.2f, MiddleAt(along - 2.2f));
        }
        foreach (bool end in new[] { false, true })
        {
            float along = end ? to - 0.1f : from + 0.1f;
            const float post = 2.2f;
            float board = Mathf.Min(2.4f, WidthAt(along) - 1.4f);
            NameBoard(FrameAt(along, MiddleAt(along), 0f), top + post + board * BoardShape / 2f, board, 0f);
            if (!IsLowered(along))
                _parts.Box(Moved(FrameAt(along, MiddleAt(along), 0f), 0f, top + post / 2f, 0f), new Vector3(0.18f, post, 0.10f), White);
        }
    }

    /// <summary>A place beside a crosswalk instead of on it.</summary>
    private float ClearOfPeople(float along)
    {
        foreach (var dip in _dips)
            if (along > dip.X - 0.3f && along < dip.Y + 0.3f)
                return along < (dip.X + dip.Y) / 2f ? Mathf.Max(0.5f, dip.X - 0.3f) : Mathf.Min(Length - 0.5f, dip.Y + 0.3f);
        return along;
    }

    private void Lamp(float along, float across, float up) => _parts.Face(
        At(along - 0.6f, across - 0.07f, up), At(along + 0.6f, across - 0.07f, up), At(along + 0.6f, across + 0.07f, up),
        At(along - 0.6f, across + 0.07f, up), Vector3.Down, Lit, true);

    private void Sector(Transform3D frame, float foot, float top, char letter)
    {
        foreach (int way in new[] { -1, 1 })
        {
            _parts.Box(Moved(frame, way * 0.32f, top + 2.35f, 0f), new Vector3(0.40f, 0.44f, 0.05f), White);
            foreach (int face in new[] { -1, 1 })
            {
                _parts.Box(Moved(frame, way * 0.32f, top + 2.35f, face * 0.02f), new Vector3(0.36f, 0.40f, 0.03f), Blue);
                AddLabel(letter.ToString(), Moved(frame, way * 0.32f, top + 2.34f, face * 0.045f), face > 0 ? 0f : Mathf.Pi, 0.34f, White);
            }
        }
    }

    /// <summary>A hanging board with a screen on both faces and a clock beside it.</summary>
    private void Departures(float along, float top)
    {
        foreach (int way in new[] { -1, 1 })
        {
            float middle = MiddleAt(along);
            var frame = FrameAt(along, middle + way * (middle - RoofInset) * 0.55f, 0f);
            const float up = 2.55f;
            _parts.Box(Moved(frame, 0f, top + up, 0f), new Vector3(1.3f, 0.42f, 0.16f), Blue.Darkened(0.35f));
            foreach (float at in new[] { -0.5f, 0.5f })
                Bar(frame, new Vector3(at, top + up + 0.2f, 0f), new Vector3(at, top + RoofLow + 0.2f, 0f), 0.04f, Dark);
            foreach (int face in new[] { -1, 1 })
            {
                Vector3 On(float x, float y) => frame * new Vector3(x, top + up + y, face * 0.09f);
                _parts.Face(On(-0.24f, -0.15f), On(0.60f, -0.15f), On(0.60f, 0.15f), On(-0.24f, 0.15f), frame.Basis.Z * face, Screen, true);
                _parts.Cylinder(frame * new Vector3(-0.43f, top + up, face * 0.05f), frame * new Vector3(-0.43f, top + up, face * 0.10f), 0.15f, White, 16);
                Bar(frame, new Vector3(-0.43f, top + up, face * 0.105f), new Vector3(-0.43f, top + up + 0.11f, face * 0.105f), 0.015f, Dark);
                Bar(frame, new Vector3(-0.43f, top + up, face * 0.105f), new Vector3(-0.36f, top + up + 0.03f, face * 0.105f), 0.015f, Dark);
            }
        }
    }

    /// <summary>Lamps, benches and signs of a platform without a roof.</summary>
    private void FurnishOpen()
    {
        var lamps = TrackMesher.Spread(Length, 25f).ToList();
        for (int i = 0; i < lamps.Count; i++)
        {
            float along = ClearOfPeople(lamps[i]), foot = HeightAt(along);
            var frame = FrameAt(along, Behind(along, 0.5f), foot);
            _parts.Cylinder(frame.Origin, frame * new Vector3(0f, 5f, 0f), 0.06f, Steel, 8);
            foreach (int way in _far.HasTrack(along) ? new[] { -1, 1 } : [-1])
            {
                Bar(frame, new Vector3(0f, 4.95f, 0f), new Vector3(way * 0.9f, 5.05f, 0f), 0.06f, Steel);
                _parts.Box(Moved(frame, way * 0.75f, 5.03f, 0f), new Vector3(0.6f, 0.07f, 0.24f), Dark);
                Vector3 On(float x, float z) => frame * new Vector3(way * 0.75f + x, 4.985f, z);
                _parts.Face(On(-0.25f, -0.09f), On(0.25f, -0.09f), On(0.25f, 0.09f), On(-0.25f, 0.09f), Vector3.Down, Lit, true);
            }
            float bench = along + 6f;
            if (bench < Length - 1.5f && !IsLowered(bench, 1.2f))
                Bench(bench, Behind(bench, 0.6f));
        }
        int signs = Mathf.Max(1, Mathf.RoundToInt(Length / 80f));
        foreach (float at in TrackMesher.Spread(Length, Length / signs))
        {
            // Not at the lamp that may stand in the middle.
            float along = ClearOfPeople(at + 3f), foot = HeightAt(along);
            var frame = FrameAt(along, Behind(along, 0.5f), foot);
            foreach (float post in new[] { -1f, 1f })
                Bar(frame, new Vector3(0f, 0f, post), new Vector3(0f, 2.9f, post), 0.08f, Steel);
            NameBoard(frame, 2.6f, 2.4f, Mathf.Pi / 2f);
        }
    }

    /// <summary>A blue board with a pale rim, to be read from both sides: the station's name, and below it the platform's number.</summary>
    private void NameBoard(Transform3D frame, float up, float width, float turn)
    {
        bool isOld = _platform.Style == StationStyle.Old;
        string name = isOld ? _station.ToUpperInvariant() : _station;
        string note = $"{(isOld ? "nástupiště" : "Nástupiště")} {(isOld ? Roman(_platform.Number) : _platform.Number.ToString())}";
        // Letters are a little more than half as wide as they are tall.
        float tall = Mathf.Min(width * 0.15f, (width - 0.2f) / (0.62f * Mathf.Max(name.Length, 1)));
        var board = Moved(frame, 0f, up, 0f) * new Transform3D(new Basis(Vector3.Up, turn), Vector3.Zero);
        float height = width * BoardShape;
        _parts.Box(board, new Vector3(width, height, 0.06f), White);
        foreach (int face in new[] { -1, 1 })
        {
            _parts.Box(Moved(board, 0f, 0f, face * 0.025f), new Vector3(width - 0.06f, height - 0.06f, 0.03f), Blue);
            AddLabel(name, Moved(board, 0f, height * 0.13f, face * 0.05f), face > 0 ? 0f : Mathf.Pi, tall, White);
            AddLabel(note, Moved(board, 0f, -height * 0.29f, face * 0.05f), face > 0 ? 0f : Mathf.Pi, width * 0.07f, White);
        }
    }

    private void AddLabel(string text, Transform3D place, float turn, float height, Color color) => AddChild(new Label3D
    {
        Text = text, Transform = place * new Transform3D(new Basis(Vector3.Up, turn), Vector3.Zero), FontSize = 64, OutlineSize = 0,
        PixelSize = height / 64f, Modulate = color, DoubleSided = false,
        TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
    });

    private void Bench(float along, float across)
    {
        var frame = FrameAt(along, across, HeightAt(along));
        foreach (float at in new[] { -0.7f, 0.7f })
        {
            _parts.Box(Moved(frame, 0f, 0.21f, at), new Vector3(0.40f, 0.42f, 0.06f), Dark);
            Bar(frame, new Vector3(0.18f, 0.42f, at), new Vector3(0.26f, 0.86f, at), 0.05f, Dark);
        }
        foreach (float at in new[] { -0.15f, 0f, 0.15f })
            _parts.Box(Moved(frame, at, 0.45f, 0f), new Vector3(0.12f, 0.04f, 1.7f), Wood);
        foreach (float up in new[] { 0.62f, 0.78f })
            _parts.Box(Moved(frame, 0.20f + (up - 0.5f) * 0.18f, up, 0f), new Vector3(0.04f, 0.11f, 1.7f), Wood);
    }

    private void GritBin(float along)
    {
        var frame = FrameAt(along, MiddleAt(along), HeightAt(along));
        _parts.Box(Moved(frame, 0f, 0.36f, 0f), new Vector3(0.62f, 0.64f, 1.0f), Yellow);
        _parts.Box(Moved(frame, 0f, 0.74f, 0f), new Vector3(0.74f, 0.14f, 1.14f), Yellow.Lightened(0.1f));
    }

    private void BuildOld()
    {
        var stations = Stations(0f, Length, 3f, true);
        void Edge(List<float> stations, Func<float, Line> across, float outward)
        {
            Strip(OldEdge, stations, across(0f), 0f, across(OldCoping), 0f, Vector2.Down);
            Strip(OldEdge, stations, across(0f), 0f, across(0f), 0.16f, new Vector2(outward, 0f));
            Strip(OldEdge, stations, across(0f), 0.16f, across(0.06f), 0.16f, Vector2.Up);
            Strip(OldWall, stations, across(0.06f), 0.16f, across(0.06f), null, new Vector2(outward, 0f));
            // The blocks of the edge do not quite meet, and grass grows in some of the joints.
            foreach (float along in TrackMesher.Spread(Length, 1.2f).Where(a => a >= stations[0] && a <= stations[^1]))
            {
                if (_dips.Any(d => along > d.X && along < d.Y))
                    continue;
                var frame = FrameAt(along, across(OldCoping / 2f)(along), HeightAt(along));
                _parts.Box(Moved(frame, 0f, -0.075f, 0f), new Vector3(OldCoping + 0.01f, 0.16f, 0.035f), OldJoint);
                if (_random.NextSingle() < 0.22f)
                    Tuft(along, across(OldCoping + 0.05f)(along), 0.5f + _random.NextSingle());
            }
        }
        Edge(stations, Near, -1f);
        foreach (var (part, hasTrack) in Parts(stations))
        {
            if (hasTrack)
                Edge(part, Far, 1f);
            else
                Strip(Gravel, part, Far(0f), 0f, Far(-OldSlope), null, new Vector2(0.4f, 1f));
            Strip(Gravel, part, Near(OldCoping), 0f, Far(hasTrack ? OldCoping : 0f), 0f, Vector2.Down);
        }
        EndWalls(OldWall, 0.06f);

        float room = _platform.Width - 2f * OldCoping;
        for (int i = 0; i < Length * room / 14f; i++)
            Tuft(_random.NextSingle() * Length, OldCoping + _random.NextSingle() * room, 0.8f + _random.NextSingle());

        var lamps = TrackMesher.Spread(Length, 35f).Select(ClearOfPeople).ToList();
        for (int i = 0; i < lamps.Count; i++)
        {
            float along = lamps[i];
            var frame = FrameAt(along, Behind(along, 0.4f), HeightAt(along));
            _parts.Cylinder(frame.Origin, frame * new Vector3(0f, 4.4f, 0f), 0.07f, Steel, 8);
            Bar(frame, new Vector3(0f, 4.4f, 0f), new Vector3(-0.35f, 4.75f, 0f), 0.07f, Steel);
            Bar(frame, new Vector3(-0.35f, 4.75f, 0f), new Vector3(-0.95f, 4.80f, 0f), 0.07f, Steel);
            _parts.Box(Moved(frame, -0.95f, 4.78f, 0f), new Vector3(0.60f, 0.12f, 0.28f), White);
            Vector3 On(float x, float z) => frame * new Vector3(-0.95f + x, 4.715f, z);
            _parts.Face(On(-0.25f, -0.1f), On(0.25f, -0.1f), On(0.25f, 0.1f), On(-0.25f, 0.1f), Vector3.Down, Lit, true);
            if (i == 0 || i == lamps.Count - 1)
                NameBoard(frame, 3.0f, 2f, 0f);
            float bench = along + 5f;
            if (_platform.Width >= 2.2f && bench < Length - 1.5f && !IsLowered(bench, 1.2f))
                Bench(bench, Behind(bench, 0.5f));
        }
        if (_far.Tracks.Count == 0 && _far.Doors.Count == 0 && _platform.Width >= 2f)
            RustyRail();
    }

    /// <summary>A short piece of handrail behind the middle of the platform.</summary>
    private void RustyRail()
    {
        float from = Length / 2f - 4f;
        for (int i = 0; i <= 4; i++)
        {
            float along = from + i * 2f;
            if (along < 0f || along + 2f > Length || IsLowered(along, 2f))
                return;
        }
        for (int i = 0; i <= 4; i++)
        {
            float along = from + i * 2f, foot = HeightAt(along);
            _parts.Bar(At(along, WidthAt(along) - 0.1f, foot), At(along, WidthAt(along) - 0.1f, foot + 1f), 0.05f, Rust);
            if (i < 4)
                foreach (float up in new[] { 0.5f, 1f })
                    _parts.Bar(At(along, WidthAt(along) - 0.1f, foot + up), At(along + 2f, WidthAt(along + 2f) - 0.1f, foot + up), 0.05f, Rust);
        }
    }

    /// <summary>A few blades of grass.</summary>
    private void Tuft(float along, float across, float size)
    {
        if (along < 0.4f || along > Length - 0.4f || _dips.Any(d => along > d.X && along < d.Y))
            return;
        var foot = At(along, across, HeightAt(along));
        for (int i = 0; i < 7; i++)
        {
            var way = Vector3.Right.Rotated(Vector3.Up, _random.NextSingle() * Mathf.Tau);
            var side = way.Cross(Vector3.Up) * 0.016f * size;
            var root = foot + way * 0.04f * size;
            var tip = foot + way * 0.12f * size + Vector3.Up * (0.06f + 0.12f * _random.NextSingle()) * size;
            // Seen from both sides.
            foreach (int face in new[] { -1, 1 })
                _parts.Face(root - side, root + side, tip + side * 0.4f, tip - side * 0.4f, (Vector3.Up - way) * face,
                    Grass.Lightened(_random.NextSingle() * 0.18f));
        }
    }

    private static string Roman(int number)
    {
        string text = "";
        foreach (var (value, digits) in new[] { (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I") })
            for (; number >= value; number -= value)
                text += digits;
        return text;
    }

    private static StandardMaterial3D Plain(float r, float g, float b) => new() { AlbedoColor = new Color(r, g, b), Roughness = 1f };

    /// <summary>Its coordinates are metres along and across.</summary>
    private static StandardMaterial3D Textured(string name, float metres) => new()
    {
        AlbedoTexture = GD.Load<Texture2D>($"res://textures/{name}.png"), Uv1Scale = Vector3.One / metres, Roughness = 1f,
        TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
    };
}
