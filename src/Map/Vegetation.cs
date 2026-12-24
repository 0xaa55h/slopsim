using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Map;

public enum PlantKind { Spruce, Oak, Birch, Bush, Grass }

/// <param name="Size">Its height in metres.</param>
/// <param name="Turn">In radians.</param>
/// <param name="Tone">From 0 for the darkest to 1 for the lightest of its kind.</param>
public readonly record struct Plant(PlantKind Kind, Vector2 Place, float Size, float Turn, float Tone);

/// <summary>
/// Where plants grow by themselves: woods, single trees, bushes and grass. Always the same ones for
/// a map's seed; what is built only takes some of them away.
/// </summary>
public sealed class Vegetation(int seed)
{
    /// <summary>Metres along the side of a square whose trees are drawn together, and of one with grass.</summary>
    public const float WoodSquare = 256f;
    public const float GrassSquare = 32f;

    // At most one tree or bush grows by itself in every cell this wide.
    private const float TreeStep = 8f;
    private const float GrassStep = 2.6f;
    // Metres across which woods and meadows change.
    private const float WoodScale = 210f;
    // Of the noise from 0 to 1: where woods begin, and where they are dense.
    private const float WoodFrom = 0.60f;
    private const float WoodFull = 0.74f;

    /// <summary>The trees and bushes of a square, given by its number from the middle of the map.</summary>
    public IReadOnlyList<Plant> TreesIn(Vector2I square)
    {
        var plants = new List<Plant>();
        int count = Mathf.RoundToInt(WoodSquare / TreeStep);
        for (int y = 0; y < count; y++)
            for (int x = 0; x < count; x++)
            {
                var cell = new Vector2I(square.X * count + x, square.Y * count + y);
                var place = (new Vector2(cell.X, cell.Y) + new Vector2(0.1f + 0.8f * Chance(cell, 1), 0.1f + 0.8f * Chance(cell, 2))) * TreeStep;
                if (Mathf.Abs(place.X) > TileGrid.HalfWorldSize - 2f || Mathf.Abs(place.Y) > TileGrid.HalfWorldSize - 2f)
                    continue;
                float wood = Mathf.SmoothStep(WoodFrom, WoodFull, Noise(place / WoodScale, 10) * 0.75f + Noise(place / WoodScale * 3.1f, 11) * 0.25f);
                float luck = Chance(cell, 3), size = Chance(cell, 4);
                Plant Grown(PlantKind kind, float smaller = 0f)
                {
                    var (least, most) = SizesOf(kind);
                    return new(kind, place, Mathf.Lerp(least, most, size) - smaller, Chance(cell, 5) * Mathf.Tau, Chance(cell, 6));
                }
                if (luck < wood * 0.8f)
                {
                    bool isSpruce = Noise(place / 330f, 12) + (Chance(cell, 7) - 0.5f) * 0.35f > 0.5f;
                    plants.Add(isSpruce ? Grown(PlantKind.Spruce) : Chance(cell, 8) < 0.2f ? Grown(PlantKind.Birch) : Grown(PlantKind.Oak));
                }
                // Bushes grow thickest along the edges of woods.
                else if (luck > 1f - 0.018f - 0.35f * wood * (1f - wood))
                    plants.Add(Grown(PlantKind.Bush));
                else if (luck > 0.955f && luck < 0.965f)
                    plants.Add(Chance(cell, 8) < 0.3f ? Grown(PlantKind.Birch, 1f) : Grown(PlantKind.Oak, 1f));
            }
        return plants;
    }

    public IReadOnlyList<Plant> GrassIn(Vector2I square)
    {
        var plants = new List<Plant>();
        int count = Mathf.RoundToInt(GrassSquare / GrassStep);
        const float step = GrassSquare;
        for (int y = 0; y < count; y++)
            for (int x = 0; x < count; x++)
            {
                var cell = new Vector2I(square.X * count + x, square.Y * count + y);
                var place = (new Vector2(cell.X, cell.Y) + new Vector2(Chance(cell, 21), Chance(cell, 22))) * (step / count);
                // In patches, with open grass between them.
                if (Chance(cell, 23) > Mathf.SmoothStep(0.25f, 0.8f, Noise(place / 17f, 24)))
                    continue;
                plants.Add(new Plant(PlantKind.Grass, place, 0.28f + 0.42f * Chance(cell, 25), Chance(cell, 26) * Mathf.Tau, Chance(cell, 27)));
            }
        return plants;
    }

    public static Vector2I SquareAt(Vector2 point, float side) => new(Mathf.FloorToInt(point.X / side), Mathf.FloorToInt(point.Y / side));

    /// <summary>The cell something that grew by itself belongs to, which tells it from all others.</summary>
    public static Vector2I CellOf(Vector2 place) => SquareAt(place, TreeStep);

    /// <summary>The square of trees that such a cell lies in.</summary>
    public static Vector2I SquareOf(Vector2I cell) => SquareAt((new Vector2(cell.X, cell.Y) + Vector2.One / 2f) * TreeStep, WoodSquare);

    /// <summary>The lowest and the tallest of a kind, in metres.</summary>
    public static (float Least, float Most) SizesOf(PlantKind kind) => kind switch
    {
        PlantKind.Spruce => (8f, 15f), PlantKind.Oak => (6.5f, 11f), PlantKind.Birch => (7f, 11f), PlantKind.Bush => (1.1f, 2.4f), _ => (0.28f, 0.7f),
    };

    /// <summary>How far its leaves reach from its middle, in metres.</summary>
    public static float CrownOf(Plant plant) => plant.Size * plant.Kind switch
    {
        PlantKind.Spruce => 0.21f, PlantKind.Oak => 0.37f, PlantKind.Birch => 0.21f, _ => 0.7f,
    };

    public static string NameOf(PlantKind kind) => kind switch
    {
        PlantKind.Spruce => "Smrk", PlantKind.Oak => "Dub", PlantKind.Birch => "Bříza", PlantKind.Bush => "Keř", _ => "Tráva",
    };

    private float Chance(Vector2I cell, int what) => Chance(cell, what, seed);

    /// <summary>A number from 0 to 1 that is always the same for the same cell.</summary>
    public static float Chance(Vector2I cell, int what, int seed)
    {
        unchecked
        {
            uint n = (uint)cell.X * 374761393u + (uint)cell.Y * 668265263u + (uint)what * 2246822519u + (uint)seed * 3266489917u;
            n = (n ^ (n >> 13)) * 1274126177u;
            n = (n ^ (n >> 16)) * 2654435761u;
            return ((n ^ (n >> 15)) & 0xffffff) / (float)0x1000000;
        }
    }

    private float Noise(Vector2 point, int what)
    {
        var cell = new Vector2I(Mathf.FloorToInt(point.X), Mathf.FloorToInt(point.Y));
        float x = Mathf.SmoothStep(0f, 1f, point.X - cell.X), y = Mathf.SmoothStep(0f, 1f, point.Y - cell.Y);
        return Mathf.Lerp(
            Mathf.Lerp(Chance(cell, what), Chance(cell + Vector2I.Right, what), x),
            Mathf.Lerp(Chance(cell + Vector2I.Down, what), Chance(cell + Vector2I.One, what), x), y);
    }
}

/// <summary>What is built in and around a square, where some plants have to go.</summary>
public sealed class Clearing
{
    // From the centre of a track: bushes, and how much further trees stay for every metre of
    // their height. That way they never hide a track from the camera above.
    private const float BushFromTrack = 6.5f;
    private const float FurtherByHeight = 1.25f;
    private const float GrassFromTrack = 3.4f;
    private const float MostReach = 26f;
    // Planted ones may stand as near as their leaves allow, this far from the centre of a track.
    private const float PlantedFromTrack = 2.6f;

    private readonly List<TrackCurve> _tracks;
    private readonly List<Platform> _platforms;
    private readonly List<StationBuilding> _buildings;
    private readonly List<Crosswalk> _crosswalks;
    private readonly List<Rect2> _hills;

    public Clearing(TrackNetwork network, Vector2I square, float side)
        : this(network, (new Vector2(square.X, square.Y) + Vector2.One / 2f) * side, side * 0.71f)
    {
    }

    /// <summary>What is built in and around a circle.</summary>
    public Clearing(TrackNetwork network, Vector2 middle, float radius)
    {
        float reach = radius + MostReach;
        _tracks = network.Segments.Values.Select(s => s.Curve).Where(c => c.MayBeWithin(middle, reach)).ToList();
        _platforms = network.Platforms.Values.Where(p => p.Path.Any(c => c.MayBeWithin(middle, reach))).ToList();
        _buildings = network.Buildings.Values.Where(b => b.Place.DistanceTo(middle) < reach + b.Size.Length()).ToList();
        _crosswalks = network.Crosswalks.Values.Where(c => c.From.DistanceTo(middle) < reach + c.Length).ToList();
        var area = new Rect2(middle, Vector2.Zero).Grow(reach);
        _hills = network.Obstacles.Where(o => o.Intersects(area)).ToList();
    }

    public bool IsFree(Plant plant) => IsFree(plant, false);

    /// <param name="isPlanted">The player wants it there, so it only has to go where it would touch something.</param>
    public bool IsFree(Plant plant, bool isPlanted)
    {
        bool isGrass = plant.Kind == PlantKind.Grass;
        float fromTrack = isGrass ? GrassFromTrack : plant.Kind == PlantKind.Bush ? BushFromTrack : BushFromTrack + plant.Size * FurtherByHeight;
        // Crowns are about half as wide as trees are tall.
        float beside = isGrass ? 0.4f : 1.5f + plant.Size * 0.35f, besideBuilding = beside + (isGrass ? 0f : 1.5f);
        if (isPlanted)
        {
            if (Mathf.Max(Mathf.Abs(plant.Place.X), Mathf.Abs(plant.Place.Y)) > TileGrid.HalfWorldSize - 2f)
                return false;
            float crown = Vegetation.CrownOf(plant);
            // Leaves of trees hang over platforms and paths.
            (fromTrack, beside, besideBuilding) = (PlantedFromTrack + crown, plant.Kind == PlantKind.Bush ? crown : 0.6f, crown);
        }
        foreach (var track in _tracks)
            if (track.MayBeWithin(plant.Place, fromTrack) && track.PointAt(track.ClosestDistance(plant.Place)).DistanceTo(plant.Place) < fromTrack)
                return false;
        return !_hills.Any(h => h.Grow(isGrass ? 0f : beside).HasPoint(plant.Place))
            && !_platforms.Any(p => p.Locate(plant.Place, isPlanted ? beside : beside + 0.6f) != null)
            && !_buildings.Any(b => b.Contains(plant.Place, besideBuilding))
            && !_crosswalks.Any(c => c.Contains(plant.Place, beside));
    }
}
