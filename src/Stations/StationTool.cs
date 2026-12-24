using System;
using System.Globalization;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>Builds platforms, crosswalks and buildings on behalf of the track tool: from a first click to a second, or by dragging.</summary>
/// <param name="host">Holds the building that is shown before it is put up.</param>
/// <param name="highlight">Shows a ribbon along a curve: whether it is good, its width and its height.</param>
public sealed class StationTool(TrackNetwork network, TrackPanel panel, Node host, Action<TrackCurve, bool, float, float> highlight)
{
    // Platforms are begun beside the track, not on it.
    private const float PlatformPick = 9f;
    private const float CrosswalkPick = 30f;
    private const float Ribbon = 0.62f;

    private readonly record struct Beginning(Vector2 Place, Vector2 Outward, float Heading);

    private Beginning? _start;

    private BuildingModel? _ghost;
    private (BuildingKind Kind, float Floor, string Name) _ghostOf;
    // Of 90 degrees each.
    private int _turns;

    public bool HasStart => _start != null;

    /// <summary>Turns the next building.</summary>
    public void Turn() => _turns = (_turns + 1) % 4;

    public void HideGhost()
    {
        if (_ghost is { Visible: true } ghost)
            ghost.Visible = false;
    }

    /// <summary>Drops what was begun. False if there was nothing.</summary>
    public bool Cancel()
    {
        bool had = HasStart;
        _start = null;
        return had;
    }

    public void Click(TrackMode mode, Vector2 ground)
    {
        if (mode == TrackMode.Building)
        {
            if (BuildingPlanner.Plan(network, ground, panel.BuildingKind, _turns) is { IsValid: true } building)
                network.Add(building.Building);
            return;
        }
        if (_start is not { } start)
        {
            _start = BeginAt(mode, ground);
            return;
        }
        if (mode == TrackMode.Platform)
        {
            if (PlanPlatform(start, ground) is not { IsValid: true } plan)
                return;
            _start = null;
            network.Add(plan.Platform!);
        }
        else if (PlanCrosswalk(start, ground) is { IsValid: true } plan)
        {
            _start = null;
            network.Add(plan.Crosswalk);
        }
    }

    /// <summary>Shows what a click would do and returns the status text.</summary>
    public string Preview(TrackMode mode, Vector2 ground)
    {
        if (mode == TrackMode.Building)
            return PreviewBuilding(ground);
        bool isPlatform = mode == TrackMode.Platform;
        if (_start is not { } start)
        {
            if (BeginAt(mode, ground) is not { } begun)
                return isPlatform ? "Ukaž vedle koleje, kde má nástupiště začínat" : "Ukaž vedle kolejí, kde má přechod začínat";
            if (!isPlatform)
            {
                highlight(new TrackCurve(begun.Place - begun.Outward, begun.Outward.Angle(), 2f, 0f), true, 2f * Crosswalk.HalfWidth, Ribbon);
                return "Klepni na začátek a za koleje, nebo táhni";
            }
            var edge = begun.Place + begun.Outward * 2.2f;
            highlight(new TrackCurve(edge - TrackCurve.Direction(begun.Heading) * 2f, begun.Heading, 4f, 0f), true, 1f, Ribbon);
            return "Klepni na začátek a konec, nebo táhni podél koleje";
        }
        if (isPlatform)
        {
            var plan = PlanPlatform(start, ground);
            if (plan.Platform is not { } platform)
                return plan.Problem!;
            Highlight(platform, plan.IsValid);
            return plan.Problem ?? $"{platform.Length:0} m, šířka {Metres(platform.Width)}{(plan.IsIsland ? ", mezi kolejemi" : "")}";
        }
        var crossing = PlanCrosswalk(start, ground);
        Highlight(crossing.Crosswalk, crossing.IsValid);
        return crossing.Problem ?? $"{crossing.Crosswalk.Length:0} m, kolejí: {crossing.Tracks}";
    }

    private string PreviewBuilding(Vector2 ground)
    {
        var plan = BuildingPlanner.Plan(network, ground, panel.BuildingKind, _turns);
        var building = plan.Building;
        bool isKnown = network.Stations.TryGetValue(building.StationId, out var station);
        string name = station?.Name ?? NamedStation.NextName(network.Stations.Values);
        var shown = (building.Kind, BuildingModel.FloorOf(network, building), name);
        if (_ghost == null || _ghostOf != shown)
        {
            _ghost?.QueueFree();
            host.AddChild(_ghost = new BuildingModel(building, shown.Item2, name));
            _ghostOf = shown;
        }
        _ghost.Transform = building.Frame;
        _ghost.Visible = true;
        Highlight(building, plan.IsValid);
        return plan.Problem ?? $"{(isKnown ? "Stanice" : "Nová stanice")} {name}. Klepnutím postavíš, R otočí";
    }

    public StationBuilding? FindBuilding(Vector2 ground) => network.Buildings.Values.FirstOrDefault(b => b.Contains(ground));

    /// <summary>Marks the ground under a building and a little around it.</summary>
    public void Highlight(StationBuilding building, bool isGood)
    {
        const float around = 0.8f;
        var half = TrackCurve.RightOf(building.Facing) * (building.Size.X / 2f + around);
        highlight(TrackCurve.Straight(building.Place - half, building.Place + half), isGood, building.Size.Y + 2f * around, 0.1f);
    }

    public Platform? FindPlatform(Vector2 ground) => network.Platforms.Values.FirstOrDefault(p => p.Locate(ground) != null);

    public Crosswalk? FindCrosswalk(Vector2 ground) => network.Crosswalks.Values.FirstOrDefault(c => c.Contains(ground));

    public void Highlight(Platform platform, bool isGood)
    {
        // In short pieces where its width changes.
        const float piece = 6f;
        float before = 0f;
        foreach (var curve in platform.Path)
        {
            int pieces = platform.Widths == null ? 1 : Mathf.CeilToInt(curve.Length / piece);
            for (int i = 0; i < pieces; i++)
            {
                float from = curve.Length * i / pieces, to = curve.Length * (i + 1) / pieces;
                float width = platform.WidthAt(before + (from + to) / 2f);
                if (curve.Slice(from, to).Offset(platform.Side * (platform.Edge + width / 2f)) is { } middle)
                    highlight(middle, isGood, width, platform.Top + 0.06f);
            }
            before += curve.Length;
        }
    }

    public void Highlight(Crosswalk crosswalk, bool isGood) =>
        highlight(TrackCurve.Straight(crosswalk.From, crosswalk.To), isGood, 2f * Crosswalk.HalfWidth, Ribbon);

    private PlatformPlan PlanPlatform(Beginning start, Vector2 ground) =>
        PlatformPlanner.Plan(network, start.Place, start.Outward, ground, panel.PlatformWish);

    private CrosswalkPlan PlanCrosswalk(Beginning start, Vector2 ground) =>
        CrosswalkPlanner.Plan(network, start.Place, start.Heading, ground, panel.CrosswalkStyle);

    private Beginning? BeginAt(TrackMode mode, Vector2 ground)
    {
        bool isPlatform = mode == TrackMode.Platform;
        if (network.Find(ground, isPlatform ? PlatformPick : CrosswalkPick) is not { } place)
            return null;
        var curve = network.Segments[place.SegmentId].Curve;
        float heading = curve.HeadingAt(place.Distance);
        var onTrack = curve.PointAt(place.Distance);
        var outward = TrackCurve.RightOf(heading) * ((ground - onTrack).Dot(TrackCurve.RightOf(heading)) >= 0f ? 1f : -1f);
        return new Beginning(isPlatform ? onTrack : ground, outward, heading);
    }

    public static string Metres(float metres) => metres.ToString("0.0", CultureInfo.InvariantCulture).Replace('.', ',') + " m";
}
