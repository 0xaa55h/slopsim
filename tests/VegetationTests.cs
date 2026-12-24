using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Map;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Tests;

/// <summary>Where plants grow and where they do not, without a scene.</summary>
public static class VegetationTests
{
    public static void Run(Action<bool, string> check)
    {
        var plants = new Vegetation(1);
        var squares = new List<Vector2I>();
        for (int y = -8; y < 8; y++)
            for (int x = -8; x < 8; x++)
                squares.Add(new Vector2I(x, y));
        var bySquare = squares.ToDictionary(s => s, plants.TreesIn);
        int trees = bySquare.Values.Sum(p => p.Count);
        check(trees is > 15000 and < 90000, $"the map has woods ({trees} plants)");
        check(bySquare.Values.Max(p => p.Count) > 4 * bySquare.Values.Min(p => p.Count) + 50, "and open country");
        check(bySquare.All(s => s.Value.All(p => Vegetation.SquareAt(p.Place, Vegetation.WoodSquare) == s.Key)), "every plant is in its square");
        check(plants.TreesIn(new(2, 3)).SequenceEqual(new Vegetation(1).TreesIn(new(2, 3))), "same seed, same plants");
        check(!plants.TreesIn(new(2, 3)).SequenceEqual(new Vegetation(2).TreesIn(new(2, 3))), "another seed, others");
        check(plants.GrassIn(new(3, -4)).All(p => Vegetation.SquareAt(p.Place, Vegetation.GrassSquare) == new Vector2I(3, -4)), "so is all grass");

        var network = new TrackNetwork();
        var line = TrackCurve.Straight(new Vector2(10, 100), new Vector2(250, 130));
        network.Build(TrackAnchor.Free(line.Start), TrackAnchor.Free(line.End), [line], default);
        network.Add(PlatformPlanner.Plan(network, line.PointAt(50), new Vector2(0, 1), line.PointAt(150), new(StationStyle.Modern, false, null)).Platform!);
        network.Add(BuildingPlanner.Plan(network, line.PointAt(100) + new Vector2(-2, 14), BuildingKind.Country, 0).Building);
        network.AddObstacle(new Rect2(100, 200, 40, 40));
        var clearing = new Clearing(network, Vector2I.Zero, Vegetation.WoodSquare);
        // Everywhere, not only where something happens to grow.
        var tall = new List<Plant>();
        for (int y = 0; y < 128; y++)
            for (int x = 0; x < 128; x++)
                tall.Add(new Plant(PlantKind.Spruce, new Vector2(x, y) * 2f, 12f, 0f, 0f));
        float FromTrack(Plant p) => line.PointAt(line.ClosestDistance(p.Place)).DistanceTo(p.Place);
        var kept = tall.Where(clearing.IsFree).ToList();
        check(kept.All(p => FromTrack(p) > 20f) && kept.Count > 9000, "tall trees keep well away from track");
        check(kept.All(p => network.Buildings.Values.All(b => !b.Contains(p.Place, 4f)) && !network.Obstacles[0].Grow(3f).HasPoint(p.Place)), "and from buildings and tunnels");
        var low = tall.Select(p => p with { Kind = PlantKind.Bush, Size = 1.5f }).Where(clearing.IsFree).ToList();
        check(low.Count > kept.Count && low.All(p => FromTrack(p) >= 6.5f), "bushes come nearer");
        var grass = tall.Select(p => p with { Kind = PlantKind.Grass, Size = 0.5f }).Where(clearing.IsFree).ToList();
        check(grass.Count > low.Count && grass.All(p => network.Platforms.Values.All(o => o.Locate(p.Place) == null)), "grass nearer still, but not onto platforms");
    }

    /// <summary>Planting and felling, still without a scene.</summary>
    public static void RunPlanting(Action<bool, string> check)
    {
        var network = new TrackNetwork();
        var line = TrackCurve.Straight(new Vector2(0, 0), new Vector2(200, 0));
        network.Build(TrackAnchor.Free(line.Start), TrackAnchor.Free(line.End), [line], default);
        foreach (var kind in new PlantKind?[] { null, PlantKind.Spruce, PlantKind.Oak, PlantKind.Birch, PlantKind.Bush })
        {
            var plants = PlantPlanner.PlanMany(network, [], kind, new(100, 0), 25f);
            check(plants.Count > 15 && plants.All(p => p.Place.DistanceTo(new(100, 0)) <= 25f && (kind == null || p.Kind == kind)), $"a circle gets {plants.Count} of {kind?.ToString() ?? "all kinds"}");
            check(plants.All(p => Mathf.Abs(p.Place.Y) - Vegetation.CrownOf(p) > 2.5f), "none of which reaches into the track");
            check(PlantPlanner.PlanMany(network, plants, kind, new(100, 0), 25f).Count == 0, "then it is full");
        }
        check(PlantPlanner.PlanMany(network, [], null, new(100, 0), 25f).Select(p => p.Kind).Distinct().Count() == 3, "a mixture has every kind of tree");
        check(PlantPlanner.PlanOne(network, [], PlantKind.Oak, new(50, 3), 0) == null, "a single one does not go onto track either");
        var one = PlantPlanner.PlanOne(network, [], PlantKind.Oak, new(50, 9), 0);
        check(one is { Kind: PlantKind.Oak, Place: { X: 50f, Y: 9f } } && PlantPlanner.PlanOne(network, [], PlantKind.Oak, new(50, 9), 1) != one, "but beside it, and there are different ones");
        check(PlantPlanner.PlanOne(network, [one!.Value], PlantKind.Oak, new(50.5f, 9), 0) == null, "and not into another");

        var wild = new Vegetation(1).TreesIn(new(1, 1));
        network.ChangePlants([one.Value], []);
        network.ChangePlants([], [one.Value, wild[0], wild[1]]);
        check(network.Planted.Count == 0 && network.Felled.Count == 2 && network.Felled.Contains(Vegetation.CellOf(wild[0].Place)), "planted ones are gone when felled, others are remembered");
        check(network.Undo() && network.Planted.Count == 1 && network.Felled.Count == 0, "which undoes");
        network.ChangePlants([], [wild[0]]);
        network.ChangePlants([], [wild[1]], true);
        check(network.Felled.Count == 2 && network.Undo() && network.Felled.Count == 0, "and a stroke does in one step");
        check(wild.Select(p => Vegetation.CellOf(p.Place)).Distinct().Count() == wild.Count && wild.All(p => Vegetation.SquareOf(Vegetation.CellOf(p.Place)) == new Vector2I(1, 1)),
            "each wild one has a cell of its own");
    }
}
