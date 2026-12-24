using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>A building of a station to look at. X runs along its front, Z out of it.</summary>
public partial class BuildingModel : Node3D
{
    /// <summary>Walls standing on a rectangle, given by its middle and its size.</summary>
    private readonly record struct Block(float X, float Z, float Width, float Depth, float Foot, float Top);

    /// <param name="Bars">How many panes lie side by side and one above the other.</param>
    private readonly record struct Opening(float Width, float Height, Color Frame, bool IsArched, Vector2I Bars);

    private const int Front = 0, Right = 1, Back = 2, Left = 3;

    private static readonly Color Glass = new(0.20f, 0.29f, 0.35f);
    private static readonly Color White = new(0.92f, 0.92f, 0.89f);
    private static readonly Color Plinth = new(0.47f, 0.46f, 0.43f);
    private static readonly Color Terrace = new(0.62f, 0.61f, 0.58f);
    private static readonly Color Blue = new(0.12f, 0.23f, 0.47f);
    private static readonly Color Dark = new(0.15f, 0.16f, 0.18f);
    private static readonly Color Steel = new(0.62f, 0.64f, 0.66f);
    private static readonly Color Brick = new(0.55f, 0.29f, 0.21f);
    private static readonly Color Wood = new(0.36f, 0.24f, 0.15f);
    private static readonly Color Lit = new(1f, 0.98f, 0.90f);

    private readonly ModelBuilder _parts = new();
    private readonly string _name;

    /// <param name="floor">Height of its floor, level with the platform it stands behind.</param>
    public BuildingModel(StationBuilding building, float floor, string name)
    {
        _name = name;
        Name = $"Building{building.Id}";
        Transform = building.Frame;
        var size = building.Size;
        _parts.Box(new Vector3(0f, floor / 2f, 0f), new Vector3(size.X, floor, size.Y), Terrace);
        // Down to the street behind it.
        for (int i = 1; floor - 0.17f * i > 0.05f; i++)
            _parts.Box(new Vector3(0f, (floor - 0.17f * i) / 2f, -size.Y / 2f - 0.32f * i + 0.16f), new Vector3(3.2f, floor - 0.17f * i, 0.32f), Terrace.Darkened(0.06f * (i % 2 + 1)));
        switch (building.Kind)
        {
            case BuildingKind.Country:
                BuildCountry(floor);
                break;
            case BuildingKind.Town:
                BuildTown(floor);
                break;
            case BuildingKind.Modern:
                BuildModern(floor);
                break;
            default:
                BuildSignalBox(floor);
                break;
        }
        AddChild(new MeshInstance3D { Mesh = _parts.Build() });
    }

    // Godot needs one without parameters.
    public BuildingModel() : this(new StationBuilding(0, BuildingKind.Country, Vector2.Zero, 0f), 0.2f, "")
    {
    }

    /// <summary>The floor is level with the platform in front of it, or just above the ground.</summary>
    public static float FloorOf(TrackNetwork network, StationBuilding building)
    {
        var front = building.Place + TrackCurve.Direction(building.Facing) * (building.Size.Y / 2f + 1f);
        return network.Platforms.Values.Where(p => p.Locate(front) != null).Select(p => p.Top).DefaultIfEmpty(0.2f).Max();
    }

    private void BuildCountry(float floor)
    {
        Color plaster = new(0.86f, 0.74f, 0.50f), tiles = new(0.60f, 0.26f, 0.17f);
        var middle = new Block(0f, -1.4f, 9.6f, 8.2f, floor, floor + 6.9f);
        Walls(middle, plaster);
        Gable(middle, 3.1f, 0.55f, tiles, plaster);
        Opening door = new(1.3f, 2.3f, Wood, false, new(2, 3)), window = new(1.1f, 1.6f, White, false, new(2, 2));
        foreach (int way in new[] { Front, Back })
        {
            Row(middle, way, 4, 5.35f, window, _ => true);
            Row(middle, way, 4, 1.75f, window, i => i is 0 or 3);
            Row(middle, way, 3, 1.15f, door, i => i == 1);
        }
        foreach (int side in new[] { -1, 1 })
        {
            var wing = new Block(side * 7.1f, -1.4f, 4.6f, 6.6f, floor, floor + 3.7f);
            Walls(wing, plaster);
            Hip(wing, 1.8f, 0.45f, tiles);
            foreach (int way in new[] { Front, Back })
                Row(wing, way, 2, 1.75f, window, _ => true);
            Row(wing, side > 0 ? Right : Left, 2, 1.75f, window, _ => true);
            // An attic window and a chimney.
            _parts.Box(new Vector3(side * 2.4f, floor + 9.7f, -2.6f), new Vector3(0.6f, 1.7f, 0.6f), Brick);
            _parts.Box(new Vector3(side * 2.4f, floor + 10.6f, -2.6f), new Vector3(0.76f, 0.14f, 0.76f), Plinth);
        }
        foreach (int way in new[] { Left, Right })
            Window(On(middle, way), 0f, 7.6f - 0.35f, new Opening(0.9f, 1.1f, White, true, new(2, 1)));

        // A roof on wooden posts to wait below.
        const float low = 3.0f, high = 3.7f;
        float from = middle.Z + middle.Depth / 2f, to = 5.4f;
        Plate(new Vector3(-6f, floor + high, from), new Vector3(6f, floor + high, from), new Vector3(6f, floor + low, to), new Vector3(-6f, floor + low, to), 0.1f, tiles);
        for (int i = 0; i < 5; i++)
        {
            float x = -5.7f + i * 2.85f;
            _parts.Bar(new Vector3(x, floor, to - 0.3f), new Vector3(x, floor + low + 0.05f, to - 0.3f), 0.17f, Wood);
            foreach (int side in new[] { -1, 1 })
                if (i + side is >= 0 and < 5)
                    _parts.Bar(new Vector3(x, floor + low - 0.75f, to - 0.3f), new Vector3(x + side * 0.65f, floor + low - 0.05f, to - 0.3f), 0.1f, Wood);
        }
        _parts.Bar(new Vector3(-6f, floor + low - 0.02f, to - 0.3f), new Vector3(6f, floor + low - 0.02f, to - 0.3f), 0.17f, Wood);
        Board(On(middle, Front), 4.0f, 3.4f);
        Board(On(middle, Back), 3.6f, 3.4f);
        Clock(On(middle, Front).TranslatedLocal(new Vector3(0f, 5.5f, 0f)), 0.42f);
        Bench(new Vector3(-2.6f, floor, from + 0.45f));
        Bench(new Vector3(2.6f, floor, from + 0.45f));
    }

    private void BuildTown(float floor)
    {
        Color plaster = new(0.87f, 0.81f, 0.67f), trim = new(0.95f, 0.92f, 0.85f), slate = new(0.33f, 0.36f, 0.39f);
        const float z = -2.4f;
        var hall = new Block(0f, z, 14f, 12f, floor, floor + 10.8f);
        Walls(hall, plaster);
        Trim(hall, trim, 5.2f, 10.5f);
        Mansard(hall, 2.8f, 2.0f, slate);
        Opening tall = new(2.5f, 4.6f, White, true, new(3, 4)), window = new(1.25f, 2.1f, White, false, new(2, 3)), low = new(1.3f, 2.4f, White, true, new(2, 2));
        Opening door = new(2.1f, 3.1f, Wood, true, new(2, 2));
        foreach (int way in new[] { Front, Back })
        {
            Row(hall, way, 3, 5.6f + 2.4f, tall, _ => true);
            Row(hall, way, 3, 1.55f, door, _ => true);
            // Pillars between the great windows, and a gable with a clock above them.
            var wall = On(hall, way);
            foreach (float x in new[] { -6.5f, -2.35f, 2.35f, 6.5f })
                _parts.Box(wall.TranslatedLocal(new Vector3(x, 5.4f, 0.08f)), new Vector3(0.6f, 10.8f, 0.3f), trim);
            _parts.Slab(wall, ModelBuilder.Rounded(0.3f, new Vector2(-3.6f, 10.6f), new Vector2(3.6f, 10.6f), new Vector2(2.3f, 12.9f), new Vector2(-2.3f, 12.9f)), -0.6f, 0.2f, trim);
            Clock(wall.TranslatedLocal(new Vector3(0f, 11.75f, 0.2f)), 0.85f);
        }
        foreach (int side in new[] { -1, 1 })
        {
            var wing = new Block(side * 12.6f, z, 11.2f, 9.4f, floor, floor + 7.4f);
            Walls(wing, plaster);
            Trim(wing, trim, 3.75f, 7.2f);
            Hip(wing, 2.6f, 0.4f, slate);
            var end = new Block(side * 20.4f, z, 4.6f, 10.6f, floor, floor + 8.3f);
            Walls(end, plaster);
            Trim(end, trim, 3.75f, 8.1f);
            Mansard(end, 2.2f, 1.2f, slate);
            foreach (int way in new[] { Front, Back })
            {
                Row(wing, way, 4, 5.5f, window, _ => true);
                Row(wing, way, 4, 1.75f, low, _ => true);
                Row(end, way, 1, 5.6f, window with { Width = 2.0f, Bars = new(3, 3) }, _ => true);
                Row(end, way, 1, 1.75f, low with { Width = 2.0f, Bars = new(3, 2) }, _ => true);
            }
            foreach (float up in new[] { 1.75f, 5.6f })
                Row(end, side > 0 ? Right : Left, 3, up, up < 3f ? low : window, _ => true);
            foreach (float x in new[] { 9.6f, 15.4f })
            {
                _parts.Box(new Vector3(side * x, floor + 10f, z), new Vector3(0.7f, 1.8f, 1.1f), Brick);
                _parts.Box(new Vector3(side * x, floor + 10.95f, z), new Vector3(0.86f, 0.16f, 1.26f), Plinth);
            }
        }
        // A glazed iron roof all along the tracks.
        const float from = 3.6f, to = 8.2f, height = 4.55f;
        for (int i = 0; i < 22; i++)
        {
            float x = -22f + i * 2f;
            Plate(new Vector3(x, floor + height + 0.55f, from), new Vector3(x + 2f, floor + height + 0.55f, from),
                new Vector3(x + 2f, floor + height, to), new Vector3(x, floor + height, to), 0.08f, i % 2 == 0 ? new Color(0.50f, 0.58f, 0.60f) : new Color(0.55f, 0.63f, 0.65f));
        }
        for (int i = 0; i <= 8; i++)
        {
            float x = -21.6f + i * 5.4f;
            _parts.Cylinder(new Vector3(x, floor, to - 0.5f), new Vector3(x, floor + height, to - 0.5f), 0.11f, Dark, 8);
            _parts.Box(new Vector3(x, floor + 0.2f, to - 0.5f), new Vector3(0.4f, 0.4f, 0.4f), Dark);
            _parts.Bar(new Vector3(x, floor + height - 0.05f, to), new Vector3(x, floor + height + 0.45f, from), 0.12f, Dark);
            if (i % 2 == 1)
                Bench(new Vector3(x, floor, from - 0.35f));
        }
        _parts.Bar(new Vector3(-22f, floor + height, to), new Vector3(22f, floor + height, to), 0.16f, Dark);
        Board(new Transform3D(Basis.Identity, new Vector3(0f, floor, to + 0.05f)), height + 0.25f, 6.4f);
        Board(On(hall, Back), 4.35f, 7.2f);
    }

    private void BuildModern(float floor)
    {
        Color white = new(0.90f, 0.91f, 0.91f), graphite = new(0.24f, 0.26f, 0.28f), panel = new(0.66f, 0.42f, 0.26f), glass = new(0.32f, 0.47f, 0.54f);
        const float z = -1.6f;
        // The hall: glass between slim columns, below a roof that reaches far out.
        var hall = new Block(-6.2f, z, 22f, 10.4f, floor, floor + 7.4f);
        _parts.Box(Middle(hall), new Vector3(hall.Width, 7.4f, hall.Depth), glass);
        for (int way = 0; way < 4; way++)
        {
            var wall = On(hall, way);
            float width = way % 2 == 0 ? hall.Width : hall.Depth;
            int bays = Mathf.RoundToInt(width / 2.2f);
            for (int i = 0; i <= bays; i++)
                _parts.Box(wall.TranslatedLocal(new Vector3(width * (i / (float)bays - 0.5f), 3.7f, 0.05f)), new Vector3(i % 2 == 0 ? 0.16f : 0.08f, 7.4f, 0.14f), graphite);
            foreach (float up in new[] { 0.1f, 2.9f, 5.2f, 7.3f })
                _parts.Box(wall.TranslatedLocal(new Vector3(0f, up, 0.04f)), new Vector3(width, up is 2.9f ? 0.22f : 0.12f, 0.12f), graphite);
            if (way % 2 != 0)
                continue;
            // Sliding doors with light behind them.
            _parts.Box(wall.TranslatedLocal(new Vector3(0f, 1.4f, 0.12f)), new Vector3(4.4f, 2.8f, 0.2f), graphite);
            foreach (float x in new[] { -1.05f, 1.05f })
                _parts.Box(wall.TranslatedLocal(new Vector3(x, 1.35f, 0.2f)), new Vector3(1.9f, 2.5f, 0.1f), glass.Lightened(0.35f));
        }
        _parts.Box(new Vector3(hall.X, floor + 7.75f, z + 0.3f), new Vector3(24.6f, 0.7f, 13.4f), white);
        _parts.Box(new Vector3(hall.X, floor + 7.38f, z + 0.3f), new Vector3(24.2f, 0.06f, 13f), graphite);
        // Windows in its roof.
        foreach (float x in new[] { -7f, 0f, 7f })
            _parts.Box(new Vector3(hall.X + x, floor + 8.2f, z), new Vector3(4.2f, 0.24f, 5.2f), glass.Lightened(0.15f));

        // Offices and shops, clad in warm panels.
        var side = new Block(11.8f, z - 0.4f, 13.4f, 9.6f, floor, floor + 4.6f);
        _parts.Box(Middle(side), new Vector3(side.Width, 4.6f, side.Depth), panel);
        for (int way = 0; way < 4; way++)
        {
            var wall = On(side, way);
            float width = way % 2 == 0 ? side.Width : side.Depth;
            for (float x = -width / 2f + 0.6f; x < width / 2f - 0.1f; x += 0.6f)
                _parts.Box(wall.TranslatedLocal(new Vector3(x, 2.3f, 0f)), new Vector3(0.04f, 4.6f, 0.03f), panel.Darkened(0.25f));
            if (way == Left)
                continue;
            _parts.Box(wall.TranslatedLocal(new Vector3(0f, 1.75f, 0.03f)), new Vector3(width - 2f, 2.3f, 0.1f), graphite);
            int panes = Mathf.RoundToInt((width - 2f) / 1.6f);
            for (int i = 0; i < panes; i++)
                _parts.Box(wall.TranslatedLocal(new Vector3((i - (panes - 1) / 2f) * (width - 2f) / panes, 1.75f, 0.07f)), new Vector3((width - 2f) / panes - 0.12f, 2.1f, 0.08f), glass);
        }
        _parts.Box(new Vector3(side.X, floor + 4.75f, side.Z), new Vector3(side.Width + 0.3f, 0.35f, side.Depth + 0.3f), graphite);
        foreach (var (x, size) in new[] { (9.5f, 1.6f), (14f, 2.4f) })
            _parts.Box(new Vector3(x, floor + 5.4f, side.Z - 1f), new Vector3(size, 1f, 1.6f), Steel);

        // A thin roof to the platform.
        const float to = 8.2f, height = 3.55f;
        _parts.Box(new Vector3(0f, floor + height, (z + 5.2f + to) / 2f), new Vector3(37f, 0.22f, to - z - 5.2f), white);
        _parts.Box(new Vector3(0f, floor + height - 0.13f, (z + 5.2f + to) / 2f), new Vector3(36.6f, 0.04f, to - z - 5.6f), graphite);
        for (int i = 0; i < 7; i++)
        {
            float x = -17.4f + i * 5.8f;
            _parts.Cylinder(new Vector3(x, floor, to - 0.7f), new Vector3(x, floor + height, to - 0.7f), 0.09f, graphite, 10);
            if (i < 6)
            {
                Vector3 On(float dx, float dz) => new(x + 2.9f + dx, floor + height - 0.16f, to - 2.4f + dz);
                _parts.Face(On(-1f, -0.1f), On(1f, -0.1f), On(1f, 0.1f), On(-1f, 0.1f), Vector3.Down, Lit, true);
            }
        }
        foreach (float x in new[] { -13f, 0.5f, 7f })
            Bench(new Vector3(x, floor, z + 5.9f));

        // Big letters on both edges of the roof, and a tall clock.
        foreach (int way in new[] { 1, -1 })
            Letters(new Transform3D(new Basis(Vector3.Up, way > 0 ? 0f : Mathf.Pi), new Vector3(hall.X, floor + 8.75f, z + 0.3f + way * 6.4f)), _name, 1.25f, 21f, graphite);
        _parts.Box(new Vector3(hall.X + 11.6f, floor + 5.2f, 5.3f), new Vector3(1.3f, 10.4f, 0.5f), Blue);
        foreach (int way in new[] { 0, 2 })
            Clock(new Transform3D(new Basis(Vector3.Up, way * Mathf.Pi / 2f), new Vector3(hall.X + 11.6f, floor + 9.5f, 5.3f + (way == 0 ? 0.25f : -0.25f))), 0.52f);
    }

    /// <summary>Where a signalman looked over the tracks from above.</summary>
    private void BuildSignalBox(float floor)
    {
        Color plaster = new(0.84f, 0.80f, 0.70f), roof = new(0.36f, 0.33f, 0.31f), frame = new(0.24f, 0.38f, 0.29f);
        var foot = new Block(-0.6f, -0.3f, 5.2f, 4.2f, floor, floor + 3.6f);
        Walls(foot, Brick);
        Row(foot, Front, 2, 1.7f, new Opening(1f, 1.2f, White, true, new(2, 2)), _ => true);
        Row(foot, Back, 2, 1.15f, new Opening(1f, 2.1f, frame, false, new(1, 3)), i => i == 0);
        var top = new Block(-0.6f, -0.1f, 5.8f, 4.8f, floor + 3.6f, floor + 6.5f);
        _parts.Box(new Vector3(top.X, floor + 3.65f, top.Z), new Vector3(6.1f, 0.24f, 5.1f), frame.Darkened(0.2f));
        _parts.Box(Middle(top), new Vector3(top.Width, top.Top - top.Foot, top.Depth), plaster);
        Hip(top, 1.5f, 0.6f, roof);
        // Glass almost all the way round.
        foreach (int way in new[] { Front, Right, Left })
            Row(top, way, way == Front ? 4 : 3, 1.75f, new Opening(way == Front ? 1.25f : 1.3f, 1.7f, White, false, new(2, 2)), _ => true);
        foreach (int way in new[] { Front, Left, Right })
        {
            var wall = On(top, way);
            float width = way == Front ? top.Width : top.Depth;
            _parts.Box(wall.TranslatedLocal(new Vector3(0f, 0.45f, 0.03f)), new Vector3(width, 0.66f, 0.06f), frame);
        }
        Board(On(top, Front), 0.45f, 3.2f);

        // Stairs up the side.
        const int steps = 14;
        float right = top.X + top.Width / 2f;
        for (int i = 0; i < steps; i++)
            _parts.Box(new Vector3(right + 0.55f, floor + 3.7f * (i + 1) / steps, 2.4f - i * 0.29f), new Vector3(0.9f, 0.06f, 0.30f), Steel);
        foreach (float x in new[] { 0.1f, 1.0f })
        {
            _parts.Bar(new Vector3(right + x, floor, 2.55f), new Vector3(right + x, floor + 3.65f, -1.4f), 0.1f, frame);
            if (x > 0.5f)
                _parts.Bar(new Vector3(right + x, floor + 1f, 2.55f), new Vector3(right + x, floor + 4.7f, -1.4f), 0.05f, Steel);
        }
        _parts.Box(new Vector3(right + 0.55f, floor + 3.68f, -1.9f), new Vector3(1.1f, 0.1f, 1.1f), Steel);
        _parts.Bar(new Vector3(right + 1.05f, floor, -2.4f), new Vector3(right + 1.05f, floor + 4.7f, -2.4f), 0.08f, frame);
    }

    private static Vector3 Middle(Block block) => new(block.X, (block.Foot + block.Top) / 2f, block.Z);

    /// <summary>A frame at the foot of a wall: X along it, Y up, Z out of it.</summary>
    private static Transform3D On(Block block, int way)
    {
        var turn = new Basis(Vector3.Up, way * Mathf.Pi / 2f);
        return new Transform3D(turn, new Vector3(block.X, block.Foot, block.Z) + turn.Z * (way % 2 == 0 ? block.Depth : block.Width) / 2f);
    }

    private void Walls(Block block, Color color)
    {
        _parts.Box(Middle(block), new Vector3(block.Width, block.Top - block.Foot, block.Depth), color);
        _parts.Box(new Vector3(block.X, block.Foot + 0.3f, block.Z), new Vector3(block.Width + 0.14f, 0.6f, block.Depth + 0.14f), Plinth);
    }

    /// <summary>Ledges round a house, given by their height above its foot.</summary>
    private void Trim(Block block, Color color, params float[] heights)
    {
        foreach (float up in heights)
            _parts.Box(new Vector3(block.X, block.Foot + up, block.Z), new Vector3(block.Width + 0.3f, 0.3f, block.Depth + 0.3f), color);
    }

    /// <summary>Openings at even distances along a wall, of which some may be left out.</summary>
    private void Row(Block block, int way, int count, float up, Opening opening, Func<int, bool> isThere)
    {
        float width = way % 2 == 0 ? block.Width : block.Depth;
        for (int i = 0; i < count; i++)
            if (isThere(i))
                Window(On(block, way), (i - (count - 1) / 2f) * width / count, up, opening);
    }

    /// <summary>A window or a glazed door around a height above the wall's foot.</summary>
    private void Window(Transform3D wall, float x, float up, Opening opening)
    {
        const float rim = 0.14f, bar = 0.06f;
        var place = wall.TranslatedLocal(new Vector3(x, up, 0f));
        var (width, height) = (opening.Width, opening.Height);
        Vector2[] Outline(float more) => opening.IsArched ? Arch(width + 2f * more, height + 2f * more)
            : [new(-width / 2f - more, -height / 2f - more), new(width / 2f + more, -height / 2f - more), new(width / 2f + more, height / 2f + more), new(-width / 2f - more, height / 2f + more)];
        _parts.Slab(place, Outline(rim), 0f, 0.07f, opening.Frame, false);
        _parts.Slab(place, Outline(0f), 0.05f, 0.09f, Glass, false);
        for (int i = 1; i < opening.Bars.X; i++)
            _parts.Box(place.TranslatedLocal(new Vector3(width * (i / (float)opening.Bars.X - 0.5f), 0f, 0.1f)), new Vector3(bar, height * (opening.IsArched ? 0.92f : 1f), 0.04f), opening.Frame);
        for (int i = 1; i < opening.Bars.Y; i++)
            _parts.Box(place.TranslatedLocal(new Vector3(0f, height * (i / (float)opening.Bars.Y - 0.5f), 0.1f)), new Vector3(width, bar, 0.04f), opening.Frame);
        _parts.Box(place.TranslatedLocal(new Vector3(0f, -height / 2f - rim, 0.1f)), new Vector3(width + 0.4f, 0.1f, 0.24f), opening.Frame);
    }

    private static Vector2[] Arch(float width, float height)
    {
        const int pieces = 7;
        float radius = width / 2f, spring = height / 2f - radius * 0.7f;
        var outline = new List<Vector2> { new(-radius, -height / 2f), new(radius, -height / 2f) };
        for (int i = 0; i <= pieces; i++)
            outline.Add(new Vector2(Mathf.Cos(Mathf.Pi * i / pieces) * radius, spring + Mathf.Sin(Mathf.Pi * i / pieces) * radius * 0.7f));
        return outline.ToArray();
    }

    /// <summary>A thin plate seen from both sides, given by its upper corners.</summary>
    private void Plate(Vector3 a, Vector3 b, Vector3 c, Vector3 d, float thickness, Color color)
    {
        var down = Vector3.Down * thickness;
        var middle = (a + b + c + d) / 4f;
        _parts.Face(a, b, c, d, Vector3.Up, color);
        _parts.Face(a + down, b + down, c + down, d + down, Vector3.Down, color.Darkened(0.2f));
        foreach (var (from, to) in new[] { (a, b), (b, c), (c, d), (d, a) })
            _parts.Face(from, to, to + down, from + down, (from + to) / 2f - middle, color.Darkened(0.12f));
    }

    /// <summary>A roof falling to both long sides, with walls below its ends.</summary>
    private void Gable(Block block, float height, float beyond, Color color, Color wall)
    {
        float x = block.Width / 2f, z = block.Depth / 2f, slope = height / z, low = block.Top - beyond * slope;
        Vector3 P(float px, float up, float pz) => new(block.X + px, up, block.Z + pz);
        foreach (int side in new[] { -1, 1 })
        {
            Plate(P(-x - beyond, block.Top + height + 0.14f, 0f), P(x + beyond, block.Top + height + 0.14f, 0f), P(x + beyond, low + 0.14f, side * (z + beyond)), P(-x - beyond, low + 0.14f, side * (z + beyond)), 0.14f, color);
            Courses(P(0f, block.Top + height + 0.15f, 0f), P(0f, low + 0.15f, side * (z + beyond)), x + beyond, x + beyond, Vector3.Right, color);
            _parts.Face(P(side * x, block.Top, -z), P(side * x, block.Top, z), P(side * x, block.Top + height, 0f), P(side * x, block.Top + height, 0f), Vector3.Right * side, wall);
        }
        _parts.Bar(P(-x - beyond, block.Top + height + 0.14f, 0f), P(x + beyond, block.Top + height + 0.14f, 0f), 0.2f, color.Darkened(0.2f));
    }

    /// <summary>A roof falling to all four sides.</summary>
    private void Hip(Block block, float height, float beyond, Color color)
    {
        float x = block.Width / 2f + beyond, z = block.Depth / 2f + beyond, up = block.Top + 0.1f;
        var ridge = x > z ? new Vector2(x - z, 0f) : new Vector2(0f, z - x);
        Tier(block, new Vector2(x, z), up, ridge, up + height, color);
        _parts.Box(new Vector3(block.X, block.Top, block.Z), new Vector3(2f * x, 0.2f, 2f * z), color.Darkened(0.25f));
        _parts.Bar(new Vector3(block.X - ridge.X - 0.05f, up + height, block.Z - ridge.Y - 0.05f), new Vector3(block.X + ridge.X + 0.05f, up + height, block.Z + ridge.Y + 0.05f), 0.2f, color.Darkened(0.2f));
    }

    /// <summary>A steep roof with an almost flat one on top of it.</summary>
    private void Mansard(Block block, float height, float inset, Color color)
    {
        var outer = new Vector2(block.Width / 2f + 0.3f, block.Depth / 2f + 0.3f);
        var inner = outer - Vector2.One * inset;
        Tier(block, outer, block.Top + 0.1f, inner, block.Top + height, color);
        Tier(block, inner, block.Top + height, new Vector2(Mathf.Max(0f, inner.X - inner.Y), Mathf.Max(0f, inner.Y - inner.X)), block.Top + height + 0.7f, color.Lightened(0.08f));
        _parts.Box(new Vector3(block.X, block.Top, block.Z), new Vector3(2f * outer.X + 0.1f, 0.24f, 2f * outer.Y + 0.1f), color.Darkened(0.25f));
    }

    /// <summary>Four slopes between two rectangles, given by half of their sizes.</summary>
    private void Tier(Block block, Vector2 outer, float low, Vector2 inner, float high, Color color)
    {
        Vector3 P(Vector2 half, float up, int sx, int sz) => new(block.X + half.X * sx, up, block.Z + half.Y * sz);
        foreach (int side in new[] { -1, 1 })
        {
            _parts.Face(P(outer, low, -1, side), P(outer, low, 1, side), P(inner, high, 1, side), P(inner, high, -1, side), new Vector3(0f, 0.5f, side), color);
            _parts.Face(P(outer, low, side, -1), P(outer, low, side, 1), P(inner, high, side, 1), P(inner, high, side, -1), new Vector3(side, 0.5f, 0f), color);
            Courses(P(inner, high + 0.02f, 0, side), P(outer, low + 0.02f, 0, side), inner.X, outer.X, Vector3.Right, color);
            Courses(P(inner, high + 0.02f, side, 0), P(outer, low + 0.02f, side, 0), inner.Y, outer.Y, Vector3.Back, color);
        }
    }

    /// <summary>Darker lines across a slope from its top to its bottom, half as long as given there, so that it does not look like one sheet.</summary>
    private void Courses(Vector3 top, Vector3 bottom, float halfTop, float halfBottom, Vector3 along, Color color)
    {
        const float apart = 0.55f, wide = 0.09f;
        float length = top.DistanceTo(bottom);
        var down = (bottom - top) / length;
        var outward = along.Cross(down);
        if (outward.Y < 0f)
            outward = -outward;
        outward *= 0.015f;
        for (float at = apart; at < length - 0.1f; at += apart)
        {
            Vector3 P(float side, float where) => top + down * where + along * side * Mathf.Lerp(halfTop, halfBottom, where / length) + outward;
            _parts.Face(P(-1f, at), P(1f, at), P(1f, at + wide), P(-1f, at + wide), outward, color.Darkened(0.16f));
        }
    }

    /// <summary>The station's name on a blue board.</summary>
    private void Board(Transform3D wall, float up, float width)
    {
        float height = Mathf.Min(0.85f, width * 0.2f);
        var place = wall.TranslatedLocal(new Vector3(0f, up, 0f));
        _parts.Box(place.TranslatedLocal(new Vector3(0f, 0f, 0.1f)), new Vector3(width, height, 0.1f), White);
        _parts.Box(place.TranslatedLocal(new Vector3(0f, 0f, 0.12f)), new Vector3(width - 0.1f, height - 0.1f, 0.1f), Blue);
        Letters(place.TranslatedLocal(new Vector3(0f, 0f, 0.18f)), _name, height * 0.62f, width - 0.4f, White);
    }

    private void Letters(Transform3D place, string text, float height, float width, Color color)
    {
        height = Mathf.Min(height, width / (0.62f * Mathf.Max(text.Length, 1)));
        AddChild(new Label3D
        {
            Text = text, Transform = place, FontSize = 96, OutlineSize = 0, PixelSize = height / 96f, Modulate = color, DoubleSided = false,
            TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
        });
    }

    private void Clock(Transform3D wall, float radius)
    {
        Vector3 P(float x, float y, float z) => wall * new Vector3(x, y, z);
        _parts.Cylinder(P(0f, 0f, 0f), P(0f, 0f, 0.1f), radius * 1.12f, Dark, 20);
        _parts.Cylinder(P(0f, 0f, 0.05f), P(0f, 0f, 0.13f), radius, White, 20);
        _parts.Bar(P(0f, 0f, 0.15f), P(0f, radius * 0.78f, 0.15f), radius * 0.08f, Dark);
        _parts.Bar(P(0f, 0f, 0.15f), P(radius * 0.48f, radius * 0.24f, 0.15f), radius * 0.11f, Dark);
    }

    private void Bench(Vector3 foot)
    {
        foreach (float x in new[] { -0.7f, 0.7f })
            _parts.Box(foot + new Vector3(x, 0.21f, 0f), new Vector3(0.06f, 0.42f, 0.4f), Dark);
        foreach (float z in new[] { -0.14f, 0f, 0.14f })
            _parts.Box(foot + new Vector3(0f, 0.45f, z), new Vector3(1.7f, 0.04f, 0.11f), Wood.Lightened(0.15f));
        _parts.Box(foot + new Vector3(0f, 0.72f, -0.22f), new Vector3(1.7f, 0.24f, 0.04f), Wood.Lightened(0.15f));
    }
}
