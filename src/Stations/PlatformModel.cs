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
    private const float BoardShape = 0.23f;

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
    private readonly LongMesh _strips = new();
    private readonly ModelBuilder _parts = new();
    private readonly Random _random;

    private float Length => _platform.Length;
    private float Width => _platform.Width;
    private float Middle => _platform.Width / 2f;

    public PlatformModel(Platform platform, IReadOnlyList<Vector2> dips)
    {
        (_platform, _dips) = (platform, dips);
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
    public PlatformModel() : this(new Platform(0, 1, [new TrackCurve(Vector2.Zero, 0f, 20f, 0f)], 1, 4f, false, StationStyle.Modern, false), [])
    {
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
    private void Strip(Material material, List<float> stations, float acrossA, float? belowA, float acrossB, float? belowB, Vector2 outward)
    {
        float width = new Vector2(acrossB - acrossA, (belowA ?? _platform.Top) - (belowB ?? _platform.Top)).Length();
        for (int i = 0; i + 1 < stations.Count; i++)
        {
            float from = stations[i], to = stations[i + 1];
            Vector3 Point(float along, float across, float? below) => At(along, across, below is { } depth ? HeightAt(along) - depth : 0f);
            var frame = FrameAt(from, 0f, 0f);
            _strips.Face(material, Point(from, acrossA, belowA), Point(to, acrossA, belowA), Point(to, acrossB, belowB), Point(from, acrossB, belowB),
                new Vector2(from, acrossA), new Vector2(to, acrossA + width), frame.Basis * new Vector3(outward.X, outward.Y, 0f));
        }
    }

    private void EndWalls(Material material, float from, float to)
    {
        foreach (bool end in new[] { false, true })
        {
            float along = end ? Length : 0f;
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
        void Edge(Func<float, float> across, float outward)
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
            foreach (float along in TrackMesher.Spread(Length, 2f))
            {
                float height = HeightAt(along) - CopingDepth;
                _parts.Box(Moved(FrameAt(along, across(0.12f), 0f), 0f, height / 2f, 0f), new Vector3(0.03f, height, 0.05f), Joint);
            }
        }

        Edge(a => a, -1f);
        float back = Width;
        if (_platform.IsIsland)
        {
            Edge(a => Width - a, 1f);
            back = Width - inner;
        }
        else
        {
            Strip(Wall, stations, Width, 0f, Width, null, new Vector2(1f, 0f));
        }
        Strip(Paving, stations, inner, 0f, back, 0f, Vector2.Down);
        EndWalls(Wall, 0.12f, _platform.IsIsland ? Width - 0.12f : Width);

        if (!_platform.IsIsland)
            Railing(TrackMesher.Spread(Length, Length / Mathf.CeilToInt(Length / 2f)).Select(a => (a, Width - 0.08f)).ToList());
        foreach (float along in new[] { 0.08f, Length - 0.08f })
            if (!IsLowered(along))
                Railing([(along, 0.95f), (along, Middle), (along, _platform.IsIsland ? Width - 0.95f : Width - 0.08f)]);

        if (_platform.HasRoof && Length > 2f * RoofFrom + PillarSpacing)
            BuildRoof();
        else
            FurnishOpen();
        if (!IsLowered(Length * 0.3f, 1f))
            GritBin(Length * 0.3f);
    }

    /// <summary>Posts with two rails, left out where people cross.</summary>
    private void Railing(IReadOnlyList<(float Along, float Across)> posts)
    {
        bool IsOpen(float along) => _dips.Any(d => along > d.X - 0.2f && along < d.Y + 0.2f);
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

    private float RoofEdge => Mathf.Min(RoofMost, RoofLow + (Middle - RoofInset) * 0.28f);

    /// <summary>Height above the ground that is free below a platform's roof and its beams, or null if no roof is there.</summary>
    public static float? RoofOver(Platform platform, float along, float across)
    {
        const float margin = 1f, beams = 0.55f;
        if (!platform.HasRoof || platform.Length <= 2f * RoofFrom + PillarSpacing
            || along < RoofFrom - margin || along > platform.Length - RoofFrom + margin)
            return null;
        float middle = platform.Width / 2f;
        float edge = Mathf.Min(RoofMost, RoofLow + (middle - RoofInset) * 0.28f);
        return platform.Top + Mathf.Lerp(RoofLow, edge, Mathf.Clamp(Mathf.Abs(across - middle) / (middle - RoofInset), 0f, 1f)) - beams;
    }

    private void BuildRoof()
    {
        const float thickness = 0.07f;
        float from = RoofFrom, to = Length - RoofFrom;
        var stations = Stations(from, to, RoofPiece, false);
        float top = _platform.Top;
        foreach (int way in new[] { -1, 1 })
        {
            float outer = Middle + way * (Middle - RoofInset);
            for (int i = 0; i + 1 < stations.Count; i++)
            {
                var (a, b) = (stations[i], stations[i + 1]);
                // Corrugated sheets, seen from afar as light and darker stripes.
                var color = i % 2 == 0 ? Sheet : Sheet.Darkened(0.10f);
                foreach (var (lift, up, tone) in new[] { (thickness, 1f, color), (0f, -1f, color.Darkened(0.12f)) })
                    _parts.Face(At(a, Middle, top + RoofLow + lift), At(b, Middle, top + RoofLow + lift), At(b, outer, top + RoofEdge + lift),
                        At(a, outer, top + RoofEdge + lift), Vector3.Up * up, tone);
                _parts.Face(At(a, outer, top + RoofEdge), At(b, outer, top + RoofEdge), At(b, outer, top + RoofEdge + thickness),
                    At(a, outer, top + RoofEdge + thickness), FrameAt(a, 0f, 0f).Basis.X * way, Steel);
                // Beams along the roof.
                float half = Mathf.Lerp(Middle, outer, 0.6f), under = Mathf.Lerp(RoofLow, RoofEdge, 0.6f) - 0.05f;
                _parts.Bar(At(a, half, top + under), At(b, half, top + under), 0.10f, Dark);
                if (way > 0)
                    _parts.Bar(At(a, Middle, top + RoofLow), At(b, Middle, top + RoofLow), 0.16f, Steel);
            }
            foreach (float end in new[] { from, to })
                _parts.Bar(At(end, Middle, top + RoofLow + 0.03f), At(end, outer, top + RoofEdge + 0.03f), 0.10f, Steel);
        }

        var pillars = TrackMesher.Spread(to - from, PillarSpacing).Select(a => ClearOfPeople(from + a)).ToList();
        for (int i = 0; i < pillars.Count; i++)
        {
            float along = pillars[i], foot = HeightAt(along);
            var frame = FrameAt(along, Middle, 0f);
            _parts.Box(Moved(frame, 0f, (foot + top + RoofLow) / 2f, 0f), new Vector3(0.20f, top + RoofLow - foot, 0.26f), Dark);
            _parts.Box(Moved(frame, 0f, foot + 0.08f, 0f), new Vector3(0.36f, 0.16f, 0.42f), Dark);
            foreach (int way in new[] { -1, 1 })
            {
                float reach = way * (Middle - RoofInset - 0.25f);
                Bar(frame, new Vector3(0f, top + RoofLow - 0.35f, 0f), new Vector3(reach, top + RoofEdge - 0.12f, 0f), 0.14f, Dark);
                // Lamps halfway to the next pillar.
                if (i + 1 < pillars.Count)
                    Lamp((along + pillars[i + 1]) / 2f, Middle + way * (Middle - RoofInset) * 0.35f, top + Mathf.Lerp(RoofLow, RoofEdge, 0.35f) - 0.04f);
            }
            if (i % 2 == 0)
                Sector(frame, foot, top, (char)('A' + Math.Min(i / 2, 25)));
            else if (i % 4 == 1 && Width >= 4.5f)
                Departures(along, top);
            if (i % 2 == 1 && !IsLowered(along - 2.2f, 1.2f) && along > 5f)
                Bench(along - 2.2f, Middle);
        }
        foreach (bool end in new[] { false, true })
        {
            float along = end ? to - 0.1f : from + 0.1f;
            const float post = 2.2f;
            float board = Mathf.Min(2.4f, Width - 1.4f);
            NameBoard(FrameAt(along, Middle, 0f), top + post + board * BoardShape / 2f, board, $"Nástupiště {_platform.Number}", 0f, White);
            if (!IsLowered(along))
                _parts.Box(Moved(FrameAt(along, Middle, 0f), 0f, top + post / 2f, 0f), new Vector3(0.18f, post, 0.10f), White);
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
            var frame = FrameAt(along, Middle + way * (Middle - RoofInset) * 0.55f, 0f);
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
        float behind = _platform.IsIsland ? Middle : Width - 0.5f;
        var lamps = TrackMesher.Spread(Length, 25f).ToList();
        for (int i = 0; i < lamps.Count; i++)
        {
            float along = ClearOfPeople(lamps[i]), foot = HeightAt(along);
            var frame = FrameAt(along, behind, foot);
            _parts.Cylinder(frame.Origin, frame * new Vector3(0f, 5f, 0f), 0.06f, Steel, 8);
            foreach (int way in _platform.IsIsland ? new[] { -1, 1 } : [-1])
            {
                Bar(frame, new Vector3(0f, 4.95f, 0f), new Vector3(way * 0.9f, 5.05f, 0f), 0.06f, Steel);
                _parts.Box(Moved(frame, way * 0.75f, 5.03f, 0f), new Vector3(0.6f, 0.07f, 0.24f), Dark);
                Vector3 On(float x, float z) => frame * new Vector3(way * 0.75f + x, 4.985f, z);
                _parts.Face(On(-0.25f, -0.09f), On(0.25f, -0.09f), On(0.25f, 0.09f), On(-0.25f, 0.09f), Vector3.Down, Lit, true);
            }
            float bench = along + 6f;
            if (bench < Length - 1.5f && !IsLowered(bench, 1.2f))
                Bench(bench, _platform.IsIsland ? Middle : Width - 0.6f);
        }
        int signs = Mathf.Max(1, Mathf.RoundToInt(Length / 80f));
        foreach (float at in TrackMesher.Spread(Length, Length / signs))
        {
            // Not at the lamp that may stand in the middle.
            float along = ClearOfPeople(at + 3f), foot = HeightAt(along);
            var frame = FrameAt(along, behind, foot);
            foreach (float post in new[] { -1f, 1f })
                Bar(frame, new Vector3(0f, 0f, post), new Vector3(0f, 2.9f, post), 0.08f, Steel);
            NameBoard(frame, 2.6f, 2.4f, $"Nástupiště {_platform.Number}", Mathf.Pi / 2f, White);
        }
    }

    /// <summary>A blue board with a pale rim, to be read from both sides.</summary>
    private void NameBoard(Transform3D frame, float up, float width, string text, float turn, Color ink)
    {
        var board = Moved(frame, 0f, up, 0f) * new Transform3D(new Basis(Vector3.Up, turn), Vector3.Zero);
        float height = width * BoardShape;
        _parts.Box(board, new Vector3(width, height, 0.06f), White);
        foreach (int face in new[] { -1, 1 })
        {
            _parts.Box(Moved(board, 0f, 0f, face * 0.025f), new Vector3(width - 0.06f, height - 0.06f, 0.03f), Blue);
            AddLabel(text, Moved(board, 0f, 0f, face * 0.05f), face > 0 ? 0f : Mathf.Pi, width * 0.155f, ink);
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
        var frame = FrameAt(along, Middle, HeightAt(along));
        _parts.Box(Moved(frame, 0f, 0.36f, 0f), new Vector3(0.62f, 0.64f, 1.0f), Yellow);
        _parts.Box(Moved(frame, 0f, 0.74f, 0f), new Vector3(0.74f, 0.14f, 1.14f), Yellow.Lightened(0.1f));
    }

    private void BuildOld()
    {
        var stations = Stations(0f, Length, 3f, true);
        float back = Width;
        void Edge(Func<float, float> across, float outward)
        {
            Strip(OldEdge, stations, across(0f), 0f, across(OldCoping), 0f, Vector2.Down);
            Strip(OldEdge, stations, across(0f), 0f, across(0f), 0.16f, new Vector2(outward, 0f));
            Strip(OldEdge, stations, across(0f), 0.16f, across(0.06f), 0.16f, Vector2.Up);
            Strip(OldWall, stations, across(0.06f), 0.16f, across(0.06f), null, new Vector2(outward, 0f));
            // The blocks of the edge do not quite meet, and grass grows in some of the joints.
            foreach (float along in TrackMesher.Spread(Length, 1.2f))
            {
                if (_dips.Any(d => along > d.X && along < d.Y))
                    continue;
                var frame = FrameAt(along, across(OldCoping / 2f), HeightAt(along));
                _parts.Box(Moved(frame, 0f, -0.075f, 0f), new Vector3(OldCoping + 0.01f, 0.16f, 0.035f), OldJoint);
                if (_random.NextSingle() < 0.22f)
                    Tuft(along, across(OldCoping + 0.05f), 0.5f + _random.NextSingle());
            }
        }
        Edge(a => a, -1f);
        if (_platform.IsIsland)
        {
            Edge(a => Width - a, 1f);
            back -= OldCoping;
        }
        else
        {
            Strip(Gravel, stations, Width, 0f, Width + OldSlope, null, new Vector2(0.4f, 1f));
        }
        Strip(Gravel, stations, OldCoping, 0f, back, 0f, Vector2.Down);
        EndWalls(OldWall, 0.06f, _platform.IsIsland ? Width - 0.06f : Width);

        float room = back - OldCoping;
        for (int i = 0; i < Length * room / 14f; i++)
            Tuft(_random.NextSingle() * Length, OldCoping + _random.NextSingle() * room, 0.8f + _random.NextSingle());

        float behind = _platform.IsIsland ? Middle : Width - 0.4f;
        var lamps = TrackMesher.Spread(Length, 35f).Select(ClearOfPeople).ToList();
        for (int i = 0; i < lamps.Count; i++)
        {
            float along = lamps[i];
            var frame = FrameAt(along, behind, HeightAt(along));
            _parts.Cylinder(frame.Origin, frame * new Vector3(0f, 4.4f, 0f), 0.07f, Steel, 8);
            Bar(frame, new Vector3(0f, 4.4f, 0f), new Vector3(-0.35f, 4.75f, 0f), 0.07f, Steel);
            Bar(frame, new Vector3(-0.35f, 4.75f, 0f), new Vector3(-0.95f, 4.80f, 0f), 0.07f, Steel);
            _parts.Box(Moved(frame, -0.95f, 4.78f, 0f), new Vector3(0.60f, 0.12f, 0.28f), White);
            Vector3 On(float x, float z) => frame * new Vector3(-0.95f + x, 4.715f, z);
            _parts.Face(On(-0.25f, -0.1f), On(0.25f, -0.1f), On(0.25f, 0.1f), On(-0.25f, 0.1f), Vector3.Down, Lit, true);
            if (i == 0 || i == lamps.Count - 1)
                NameBoard(frame, 3.0f, 1.7f, $"NÁSTUPIŠTĚ {Roman(_platform.Number)}", 0f, White);
            float bench = along + 5f;
            if (Width >= 2.2f && bench < Length - 1.5f && !IsLowered(bench, 1.2f))
                Bench(bench, _platform.IsIsland ? Middle : Width - 0.5f);
        }
        if (!_platform.IsIsland && Width >= 2f)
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
            _parts.Bar(At(along, Width - 0.1f, foot), At(along, Width - 0.1f, foot + 1f), 0.05f, Rust);
            if (i < 4)
                foreach (float up in new[] { 0.5f, 1f })
                    _parts.Bar(At(along, Width - 0.1f, foot + up), At(along + 2f, Width - 0.1f, foot + up), 0.05f, Rust);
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
