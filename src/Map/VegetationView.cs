using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Map;

/// <summary>
/// Draws the plants of the map: trees and bushes everywhere, grass only near the camera. Does
/// nothing while neither the camera nor the track changes.
/// </summary>
public partial class VegetationView : Node3D
{
    // The camera above shows grass up to this many metres of view height; from higher it could not be seen.
    private const float GrassUpTo = 130f;
    // From higher than this trees are drawn in their simplest form.
    private const float SimpleFrom = 330f;
    // The same in a film, by the distance of their square, and up to where they have shadows and bushes are seen at all.
    private const float DetailInFilm = 60f;
    private const float ShadowsInFilm = 180f;
    private const float BushesInFilm = 500f;
    private const float DetailMoves = 12f;
    // Metres around the camera of a film.
    private const float GrassInFilm = 110f;
    private const float GrassMoves = 8f;
    // Metres from what the mouse points at to the foot of the tallest tree seen there, and the pixels in which any is hit.
    private const float TallestSeen = 32f;
    private const float LeastPick = 6f;
    // Metres around something built within which plants may have to go.
    private const float Reach = 27f;

    [Export] public Terrain Terrain { get; set; } = null!;
    [Export] public TrackView Tracks { get; set; } = null!;
    [Export] public CameraRig Rig { get; set; } = null!;

    /// <summary>In a film, how many times nearer things look than through a usual lens.</summary>
    public float FilmCloseness { get; set; } = 1f;

    /// <summary>How many trees and bushes stand on the map now.</summary>
    public int TreeCount => _shown.Values.Sum(p => p.Count);
    public int GrassSquares => _grass.Count;

    private TrackNetwork Network => Tracks.Network;

    private static readonly PlantKind[] Trees = [PlantKind.Spruce, PlantKind.Oak, PlantKind.Birch, PlantKind.Bush];

    private Vegetation _plants = null!;
    private readonly Dictionary<PlantKind, Mesh> _meshes = new(), _simple = new();
    private readonly Dictionary<Vector2I, IReadOnlyList<Plant>> _grown = new();
    private readonly Dictionary<Vector2I, List<(PlantKind Kind, MultiMeshInstance3D Drawn)>> _woods = new();
    private readonly Dictionary<Vector2I, (bool IsSimple, bool HasShadow, bool HasBushes)> _details = new();
    // Kind is 0 near above and 1 far above; in films it is the closeness below zero.
    private (Vector2 Place, float Kind)? _seenFrom;
    private readonly Dictionary<Vector2I, IReadOnlyList<Plant>> _shown = new();
    private ILookup<Vector2I, Plant> _planted = Array.Empty<Plant>().ToLookup(_ => Vector2I.Zero);
    private readonly Dictionary<Vector2I, Node3D> _grass = new();
    private (Vector2 Middle, float Radius)? _grassAround;
    // What the plants were cleared for.
    private IReadOnlyDictionary<int, TrackSegment> _segments = new Dictionary<int, TrackSegment>();
    private IReadOnlyDictionary<int, Platform> _platforms = new Dictionary<int, Platform>();
    private IReadOnlyDictionary<int, StationBuilding> _buildings = new Dictionary<int, StationBuilding>();
    private IReadOnlyDictionary<int, Crosswalk> _crosswalks = new Dictionary<int, Crosswalk>();
    private IReadOnlySet<Plant> _plantedFor = new HashSet<Plant>();
    private IReadOnlySet<Vector2I> _felledFor = new HashSet<Vector2I>();

    public override void _Ready()
    {
        _plants = new Vegetation(Terrain.Seed);
        foreach (var kind in Enum.GetValues<PlantKind>())
        {
            _meshes[kind] = PlantModels.Build(kind);
            _simple[kind] = PlantModels.BuildSimple(kind);
        }
        (_segments, _platforms, _buildings, _crosswalks) = (Network.Segments, Network.Platforms, Network.Buildings, Network.Crosswalks);
        int half = Mathf.CeilToInt(TileGrid.HalfWorldSize / Vegetation.WoodSquare);
        for (int y = -half; y < half; y++)
            for (int x = -half; x < half; x++)
            {
                _grown[new Vector2I(x, y)] = _plants.TreesIn(new Vector2I(x, y));
                Grow(new Vector2I(x, y));
            }
        Network.Changed += Clear;
    }

    public override void _Process(double delta)
    {
        var camera = GetViewport().GetCamera3D();
        bool isAbove = camera.Projection == Camera3D.ProjectionType.Orthogonal;
        ShowDetail(isAbove, camera);
        var focus = isAbove ? Rig.Position : camera.GlobalPosition;
        // The view reaches twice as far back as it is high, and is almost as wide.
        float radius = !isAbove ? GrassInFilm : camera.Size <= GrassUpTo ? camera.Size * 1.4f + GrassMoves : 0f;
        var middle = new Vector2(focus.X, focus.Z);
        if (_grassAround is { } last && (radius == 0f ? last.Radius == 0f
            : last.Middle.DistanceTo(middle) < GrassMoves && last.Radius >= radius - 1f && last.Radius < radius * 1.5f))
            return;
        _grassAround = (middle, radius);
        ShowGrass(middle, radius);
    }

    /// <summary>Draws every square of trees in as much detail as can be seen from where the camera is.</summary>
    private void ShowDetail(bool isAbove, Camera3D camera)
    {
        var view = isAbove ? (Vector2.Zero, camera.Size > SimpleFrom ? 1f : 0f) : (new Vector2(camera.GlobalPosition.X, camera.GlobalPosition.Z), -FilmCloseness);
        if (_seenFrom is { } last && last.Kind == view.Item2 && last.Place.DistanceTo(view.Item1) < DetailMoves)
            return;
        _seenFrom = view;
        foreach (var square in _woods.Keys)
            ShowDetail(square);
    }

    private void ShowDetail(Vector2I square)
    {
        var (place, kind) = _seenFrom ?? default;
        var (looks, hasShadow, hasBushes) = (kind > 0f, true, true);
        if (kind < 0f)
        {
            const float side = Vegetation.WoodSquare;
            var corner = new Vector2(square.X, square.Y) * side;
            float away = place.DistanceTo(place.Clamp(corner, corner + Vector2.One * side)) / -kind;
            (looks, hasShadow, hasBushes) = (away > DetailInFilm, away < ShadowsInFilm, away < BushesInFilm);
        }
        // Only what differs is set, as anything else makes the engine draw again.
        if (_details.TryGetValue(square, out var now) && now == (looks, hasShadow, hasBushes))
            return;
        _details[square] = (looks, hasShadow, hasBushes);
        foreach (var (plant, drawn) in _woods[square])
        {
            drawn.Multimesh.Mesh = (looks ? _simple : _meshes)[plant];
            drawn.CastShadow = hasShadow ? GeometryInstance3D.ShadowCastingSetting.On : GeometryInstance3D.ShadowCastingSetting.Off;
            drawn.Visible = hasBushes || plant != PlantKind.Bush;
        }
    }

    private void ShowGrass(Vector2 middle, float radius)
    {
        const float side = Vegetation.GrassSquare;
        bool IsNear(Vector2I square, float more) => radius > 0f
            && ((new Vector2(square.X, square.Y) + Vector2.One / 2f) * side).DistanceTo(middle) < radius + side * 0.71f + more;
        foreach (var square in _grass.Keys.Where(s => !IsNear(s, side)).ToList())
        {
            _grass.Remove(square, out var gone);
            gone!.QueueFree();
        }
        if (radius == 0f)
            return;
        var (from, to) = (Vegetation.SquareAt(middle - Vector2.One * radius, side), Vegetation.SquareAt(middle + Vector2.One * radius, side));
        int most = Mathf.FloorToInt(TileGrid.HalfWorldSize / side);
        for (int y = Math.Max(from.Y, -most); y <= Math.Min(to.Y, most - 1); y++)
            for (int x = Math.Max(from.X, -most); x <= Math.Min(to.X, most - 1); x++)
            {
                var square = new Vector2I(x, y);
                if (_grass.ContainsKey(square) || !IsNear(square, 0f))
                    continue;
                var clearing = new Clearing(Network, square, side);
                var node = new Node3D { Name = $"Grass{x}_{y}" };
                if (Draw(PlantKind.Grass, _plants.GrassIn(square).Where(clearing.IsFree).ToList()) is { } drawn)
                    node.AddChild(Detail.Shadowless(drawn));
                AddChild(node);
                _grass[square] = node;
            }
    }

    /// <summary>Shows the trees of a square that nothing built stands in the way of.</summary>
    private void Grow(Vector2I square)
    {
        if (_woods.Remove(square, out var old))
            foreach (var (_, drawn) in old)
                drawn.QueueFree();
        var plants = StandingIn(square);
        _shown[square] = plants;
        var wood = new List<(PlantKind, MultiMeshInstance3D)>();
        foreach (var kind in Trees)
            if (Draw(kind, plants.Where(p => p.Kind == kind).ToList()) is { } drawn)
            {
                AddChild(drawn);
                wood.Add((kind, drawn));
            }
        _woods[square] = wood;
        _details.Remove(square);
        ShowDetail(square);
    }

    private List<Plant> StandingIn(Vector2I square)
    {
        var clearing = new Clearing(Network, square, Vegetation.WoodSquare);
        return [.. _grown[square].Where(p => !Network.Felled.Contains(Vegetation.CellOf(p.Place)) && clearing.IsFree(p)),
            .. _planted[square].Where(p => clearing.IsFree(p, true))];
    }

    /// <summary>All trees and bushes that stand in a circle.</summary>
    public IReadOnlyList<Plant> Within(Vector2 centre, float radius) =>
        SquaresUnder([new Rect2(centre, Vector2.Zero).Grow(radius)], Vegetation.WoodSquare).Where(_shown.ContainsKey)
            .SelectMany(s => _shown[s]).Where(p => p.Place.DistanceTo(centre) <= radius).ToList();

    /// <summary>The tree or bush that is seen at a point of the screen. What counts is its leaves, not where it stands.</summary>
    /// <param name="ground">Where the ground is seen at that point.</param>
    public Plant? FindUnder(Vector2 mouse, Vector2 ground)
    {
        var camera = GetViewport().GetCamera3D();
        float pixels = GetViewport().GetVisibleRect().Size.Y / camera.Size;
        Plant? found = null;
        float nearest = float.PositiveInfinity;
        foreach (var plant in Within(ground, TallestSeen))
        {
            Vector2 At(float height) => camera.UnprojectPosition(TrackMesher.ToWorld(plant.Place, height * plant.Size));
            float away = Geometry2D.GetClosestPointToSegment(mouse, At(plant.Kind == PlantKind.Bush ? 0f : 0.2f), At(0.85f)).DistanceTo(mouse);
            // The one in front hides those behind it.
            float depth = -camera.ToLocal(TrackMesher.ToWorld(plant.Place)).Z;
            if (away > Mathf.Max(Vegetation.CrownOf(plant) * pixels, LeastPick) || depth >= nearest)
                continue;
            (found, nearest) = (plant, depth);
        }
        return found;
    }

    /// <summary>Shows plants that do not stand yet. The caller owns the models.</summary>
    public IEnumerable<Node3D> CreateModels(IReadOnlyList<Plant> plants) =>
        plants.GroupBy(p => p.Kind).Select(g => Draw(g.Key, g.ToList())!);

    private MultiMeshInstance3D? Draw(PlantKind kind, IReadOnlyList<Plant> plants)
    {
        if (plants.Count == 0)
            return null;
        const int stride = 16;
        var buffer = new float[plants.Count * stride];
        var (dark, light) = PlantModels.TonesOf(kind);
        for (int i = 0; i < plants.Count; i++)
        {
            var plant = plants[i];
            // A little wider or slimmer, each its own way.
            float wide = plant.Size * (0.88f + 0.24f * plant.Tone);
            float cos = Mathf.Cos(plant.Turn) * wide, sin = Mathf.Sin(plant.Turn) * wide;
            var color = dark.Lerp(light, plant.Tone);
            // Rows of the transform, then the colour.
            new[] { cos, 0f, sin, plant.Place.X, 0f, plant.Size, 0f, 0f, -sin, 0f, cos, plant.Place.Y, color.R, color.G, color.B, 1f }
                .CopyTo(buffer, i * stride);
        }
        return new MultiMeshInstance3D
        {
            Name = kind.ToString(),
            Multimesh = new MultiMesh
            {
                TransformFormat = MultiMesh.TransformFormatEnum.Transform3D, UseColors = true, Mesh = _meshes[kind], InstanceCount = plants.Count, Buffer = buffer,
            },
        };
    }

    /// <summary>Lets plants go, or grow back, around whatever has changed.</summary>
    private void Clear()
    {
        var areas = new List<Rect2>();
        void Compare<T>(IReadOnlyDictionary<int, T> before, IReadOnlyDictionary<int, T> now, Func<T, IEnumerable<Vector2>> outline) where T : class
        {
            if (ReferenceEquals(before, now))
                return;
            foreach (var (id, thing) in before.Where(p => !ReferenceEquals(now.GetValueOrDefault(p.Key), p.Value))
                .Concat(now.Where(p => !ReferenceEquals(before.GetValueOrDefault(p.Key), p.Value))))
            {
                // In pieces, as the box around a long slanting track is mostly empty.
                Vector2? last = null;
                foreach (var point in outline(thing))
                {
                    areas.Add(new Rect2(last ?? point, Vector2.Zero).Expand(point).Grow(Reach));
                    last = point;
                }
            }
        }
        static IEnumerable<Vector2> Along(TrackCurve curve)
        {
            int steps = Mathf.Max(1, Mathf.CeilToInt(curve.Length / 60f));
            return Enumerable.Range(0, steps + 1).Select(i => curve.PointAt(curve.Length * i / steps));
        }
        Compare(_segments, Network.Segments, s => Along(s.Curve));
        Compare(_platforms, Network.Platforms, p => p.Path.SelectMany(Along));
        Compare(_buildings, Network.Buildings, b => b.Points(20f));
        Compare(_crosswalks, Network.Crosswalks, c => [c.From, c.To]);
        (_segments, _platforms, _buildings, _crosswalks) = (Network.Segments, Network.Platforms, Network.Buildings, Network.Crosswalks);

        var squares = SquaresUnder(areas, Vegetation.WoodSquare);
        if (!ReferenceEquals(_plantedFor, Network.Planted))
        {
            _planted = Network.Planted.ToLookup(p => Vegetation.SquareAt(p.Place, Vegetation.WoodSquare));
            squares.UnionWith(Network.Planted.Except(_plantedFor).Concat(_plantedFor.Except(Network.Planted))
                .Select(p => Vegetation.SquareAt(p.Place, Vegetation.WoodSquare)));
        }
        if (!ReferenceEquals(_felledFor, Network.Felled))
            squares.UnionWith(Network.Felled.Except(_felledFor).Concat(_felledFor.Except(Network.Felled)).Select(Vegetation.SquareOf));
        (_plantedFor, _felledFor) = (Network.Planted, Network.Felled);
        foreach (var square in squares.Where(_woods.ContainsKey))
            // Most changes, like refitting track, leave all plants where they are.
            if (!StandingIn(square).SequenceEqual(_shown[square]))
                Grow(square);
        foreach (var square in SquaresUnder(areas, Vegetation.GrassSquare).Where(_grass.ContainsKey))
        {
            _grass.Remove(square, out var gone);
            gone!.QueueFree();
            _grassAround = null;
        }
    }

    private static HashSet<Vector2I> SquaresUnder(IEnumerable<Rect2> areas, float side)
    {
        var squares = new HashSet<Vector2I>();
        foreach (var area in areas)
        {
            var (from, to) = (Vegetation.SquareAt(area.Position, side), Vegetation.SquareAt(area.End, side));
            for (int y = from.Y; y <= to.Y; y++)
                for (int x = from.X; x <= to.X; x++)
                    squares.Add(new Vector2I(x, y));
        }
        return squares;
    }
}
