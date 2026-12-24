using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Map;

/// <summary>Works out which trees and bushes would be planted by the player.</summary>
public static class PlantPlanner
{
    // Metres between those planted together, and the least there may be between any two.
    private const float TreeStep = 6f;
    private const float BushStep = 3f;
    private const float LeastGap = 1.2f;
    // So that they do not repeat the ones that grow by themselves.
    private const int Seed = 7919;

    /// <summary>A single one, exactly here. Null if something is in its way.</summary>
    /// <param name="kind">Null for any kind of tree.</param>
    /// <param name="variant">Each has its own size and look.</param>
    public static Plant? PlanOne(TrackNetwork network, IEnumerable<Plant> standing, PlantKind? kind, Vector2 place, int variant)
    {
        var plant = Grown(kind, place, new Vector2I(variant, 0));
        return new Clearing(network, place, 0f).IsFree(plant, true) && !standing.Any(p => p.Place.DistanceTo(place) < LeastGap) ? plant : null;
    }

    /// <summary>As many as there is room for in a circle. Planning the same place again gives nothing more.</summary>
    public static IReadOnlyList<Plant> PlanMany(TrackNetwork network, IEnumerable<Plant> standing, PlantKind? kind, Vector2 centre, float radius)
    {
        var clearing = new Clearing(network, centre, radius);
        float step = kind == PlantKind.Bush ? BushStep : TreeStep;
        var others = standing.Select(p => p.Place).ToList();
        var plants = new List<Plant>();
        var (from, to) = (Vegetation.SquareAt(centre - Vector2.One * radius, step), Vegetation.SquareAt(centre + Vector2.One * radius, step));
        for (int y = from.Y; y <= to.Y; y++)
            for (int x = from.X; x <= to.X; x++)
            {
                var cell = new Vector2I(x, y);
                var place = (new Vector2(x, y) + new Vector2(0.15f + 0.7f * Vegetation.Chance(cell, 1, Seed), 0.15f + 0.7f * Vegetation.Chance(cell, 2, Seed))) * step;
                if (place.DistanceTo(centre) > radius || others.Any(o => o.DistanceTo(place) < step * 0.6f))
                    continue;
                var plant = Grown(kind, place, cell);
                if (clearing.IsFree(plant, true))
                    plants.Add(plant);
            }
        return plants;
    }

    private static Plant Grown(PlantKind? wanted, Vector2 place, Vector2I cell)
    {
        float luck = Vegetation.Chance(cell, 3, Seed);
        var kind = wanted ?? (luck < 0.4f ? PlantKind.Spruce : luck < 0.8f ? PlantKind.Oak : PlantKind.Birch);
        var (least, most) = Vegetation.SizesOf(kind);
        return new Plant(kind, place, Mathf.Lerp(least, most, Vegetation.Chance(cell, 4, Seed)),
            Vegetation.Chance(cell, 5, Seed) * Mathf.Tau, Vegetation.Chance(cell, 6, Seed));
    }
}
