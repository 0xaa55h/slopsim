using System;
using System.Collections.Generic;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Map;

/// <summary>Plants and fells trees and bushes on behalf of the track tool, one at a time or all within a circle. Dragging goes on with it.</summary>
/// <param name="circle">Shows a circle on the ground: its middle, its radius, and whether it is good.</param>
/// <param name="show">Shows a model until the preview changes.</param>
public sealed class PlantTool(TrackNetwork network, VegetationView view, TrackPanel panel, Action<Vector2, float, bool> circle, Action<Node3D> show)
{
    // Metres to drag from one single plant to the next.
    private const float BetweenTrees = 6f;
    private const float BetweenBushes = 2.5f;

    private int _variant;
    private bool _isFelling;
    private Vector2 _last;
    // Whether this stroke has changed anything yet. All of it is undone in one step.
    private bool _hasChanged;

    public bool IsWorking { get; private set; }

    private float Reach => panel.PlantReach;

    /// <summary>Takes another tree of the kind.</summary>
    public void Vary() => _variant++;

    /// <summary>Begins a stroke. False if there is nothing here to plant or to fell.</summary>
    public bool Begin(bool isFelling, Vector2 ground, Vector2 mouse)
    {
        (_isFelling, _hasChanged) = (isFelling, false);
        IsWorking = Work(ground, mouse);
        return IsWorking;
    }

    public void Drag(Vector2 ground, Vector2 mouse)
    {
        float step = Reach > 0f ? Reach / 3f : _isFelling ? 0f : panel.PlantKind == PlantKind.Bush ? BetweenBushes : BetweenTrees;
        if (IsWorking && ground.DistanceTo(_last) >= step)
            Work(ground, mouse);
    }

    public void End() => IsWorking = false;

    private bool Work(Vector2 ground, Vector2 mouse)
    {
        _last = ground;
        var plants = _isFelling ? PlanFelling(ground, mouse) : PlanPlanting(ground);
        if (plants.Count == 0)
            return false;
        network.ChangePlants(_isFelling ? [] : plants, _isFelling ? plants : [], _hasChanged);
        _hasChanged = true;
        _variant++;
        return true;
    }

    private IReadOnlyList<Plant> PlanPlanting(Vector2 ground)
    {
        var standing = view.Within(ground, Mathf.Max(Reach, 1f) + BetweenTrees);
        if (Reach > 0f)
            return PlantPlanner.PlanMany(network, standing, panel.PlantKind, ground, Reach);
        return PlantPlanner.PlanOne(network, standing, panel.PlantKind, ground, _variant) is { } plant ? [plant] : [];
    }

    private IReadOnlyList<Plant> PlanFelling(Vector2 ground, Vector2 mouse) =>
        Reach > 0f ? view.Within(ground, Reach) : view.FindUnder(mouse, ground) is { } plant ? [plant] : [];

    public string PreviewPlanting(Vector2 ground)
    {
        var plants = PlanPlanting(ground);
        foreach (var model in view.CreateModels(plants))
            show(model);
        if (Reach > 0f)
            circle(ground, Reach, plants.Count > 0);
        else if (plants.Count > 0)
            circle(ground, Vegetation.CrownOf(plants[0]), true);
        if (plants.Count == 0)
        {
            if (Reach == 0f)
                circle(ground, 1.5f, false);
            return Reach > 0f ? "Tady už není místo" : "Překáží kolej, stavba nebo jiný strom";
        }
        return Reach > 0f ? $"Klepnutím nebo tažením zasadíš: {plants.Count}" : "Klepnutím zasadíš, R vybere jiný";
    }

    /// <summary>Null if there is nothing here to fell.</summary>
    public string? PreviewFelling(Vector2 ground, Vector2 mouse)
    {
        var plants = PlanFelling(ground, mouse);
        if (Reach > 0f)
            circle(ground, Reach, false);
        if (plants.Count == 0)
            return null;
        if (Reach > 0f)
            return $"Klepnutím nebo tažením pokácíš: {plants.Count}";
        circle(plants[0].Place, Vegetation.CrownOf(plants[0]), false);
        return $"Klepnutím pokácíš: {Vegetation.NameOf(plants[0].Kind).ToLower()}, {plants[0].Size:0} m";
    }
}
