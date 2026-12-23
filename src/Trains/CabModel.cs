using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>What differs between the cabs of locomotives. Heights are above the rail top.</summary>
/// <param name="ShellAt">Half width and half length of the body at a height.</param>
/// <param name="Bends">Heights at which the shell bends.</param>
/// <param name="Windscreens">Openings as (metres right, height), the left one first.</param>
/// <param name="SideWindows">Openings as (metres from the middle of the locomotive, height).</param>
public sealed record CabShape(
    Func<float, (float Width, float Length)> ShellAt, float[] Bends, float Ceiling, float Back, Rect2[] Windscreens, Rect2[] SideWindows)
{
    public static readonly CabShape Class362 = new(Class362Model.ShapeAt, [Class362Model.Waist, Class362Model.WallTop], 3.42f, 5.60f,
        [new(-1.23f, 2.68f, 1.12f, 0.65f), new(0.11f, 2.68f, 1.12f, 0.65f)], [new(6.23f, 2.63f, 0.42f, 0.59f), new(7.04f, 2.59f, 0.38f, 0.62f)]);

    public static readonly CabShape Class754 = new(Class754Model.CabAt, [], 3.52f, 5.78f,
        [new(-1.21f, 2.78f, 1.15f, 0.63f), new(0.06f, 2.78f, 1.15f, 0.63f)], [new(5.90f, 2.79f, 0.42f, 0.58f), new(6.58f, 2.79f, 0.88f, 0.58f)]);

    /// <summary>Its only side windows are in the doors.</summary>
    public static readonly CabShape Vectron = new(VectronModel.ShapeAt, [2.36f, 2.86f, 3.16f, VectronModel.WallTop], 3.48f, 6.20f,
        [new(-1.0f, 2.55f, 0.96f, 0.82f), new(0.04f, 2.55f, 0.96f, 0.82f)], [new(6.73f, 2.525f, 0.40f, 0.60f)]);
}

/// <summary>
/// The inside of a cab, for looking out of it: walls with the openings of the windows and nothing in
/// the way of the view. Built for the front end of a vehicle's body, whose outer shell can only be
/// seen from outside.
/// </summary>
public partial class CabModel : Node3D
{
    private const float Floor = 1.30f;
    private const float Lining = 0.06f;
    // Near enough for a wide view, and far enough for the window's edge to show around it.
    private const float FromGlass = 0.65f;
    private const float LookingDown = 3f;

    /// <summary>The sun must leave this out: its shadows are too coarse for things this near.</summary>
    public const uint Layer = 1 << 10;

    private static readonly Color Wall = new(0.70f, 0.71f, 0.66f);
    private static readonly Color Frame = new(0.45f, 0.47f, 0.46f);
    private static readonly Color Rubber = new(0.10f, 0.10f, 0.11f);
    private static readonly Color Blind = new(0.42f, 0.45f, 0.44f);

    private static readonly Dictionary<CabShape, Mesh> Meshes = new();
    private readonly CabShape _shape;

    /// <summary>Where the driver's eyes are, behind the right windscreen, and which way they look.</summary>
    public Transform3D Eye
    {
        get
        {
            var glass = _shape.Windscreens[1].GetCenter();
            return new(new Basis(Vector3.Right, Mathf.DegToRad(-LookingDown)), At(glass.X, glass.Y, _shape.ShellAt(glass.Y).Length - FromGlass));
        }
    }

    public CabModel(CabShape shape)
    {
        _shape = shape;
        if (!Meshes.TryGetValue(shape, out var mesh))
            Meshes[shape] = mesh = Build();
        AddChild(new MeshInstance3D { Mesh = mesh, Layers = Layer, CastShadow = GeometryInstance3D.ShadowCastingSetting.Off });
        // Little light comes in under the roof.
        AddChild(new OmniLight3D { Position = At(0f, 3.25f, shape.Back + 0.6f), OmniRange = 2.2f, LightEnergy = 0.45f, ShadowEnabled = false });
    }

    // Godot needs one without parameters.
    public CabModel() : this(CabShape.Class362)
    {
    }

    private Mesh Build()
    {
        var model = new ModelBuilder();
        float longest = _shape.Bends.Append(Floor).Append(_shape.Ceiling).Max(h => _shape.ShellAt(h).Length);
        AddWall(model, -1.41f, 1.41f, _shape.Windscreens,
            (across, up, inset) => At(across, up, _shape.ShellAt(up).Length - inset), At(0f, 0f, -1f));
        foreach (int side in new[] { -1, 1 })
            AddWall(model, _shape.Back, longest, _shape.SideWindows,
                // The end leans back, so the walls are shorter higher up.
                (along, up, inset) => At(side * (_shape.ShellAt(up).Width - inset), up, Mathf.Min(along, _shape.ShellAt(up).Length)), At(-side, 0f, 0f));

        const float half = 1.45f;
        float top = _shape.Ceiling, back = _shape.Back, front = _shape.ShellAt(top).Length;
        model.Face(At(-half, top, back), At(half, top, back), At(half, top, front), At(-half, top, front), Vector3.Down, Wall.Lightened(0.25f));
        model.Face(At(-half, Floor, back), At(half, Floor, back), At(half, Floor, front), At(-half, Floor, front), Vector3.Up, Rubber);
        model.Face(At(-half, Floor, back), At(half, Floor, back), At(half, top, back), At(-half, top, back), At(0f, 0f, 1f), Wall);
        // Rolled-up blinds over the windscreens.
        foreach (int side in new[] { -1, 1 })
            model.Cylinder(At(side * 0.12f, top - 0.06f, front - 0.12f), At(side * 1.22f, top - 0.06f, front - 0.12f), 0.03f, Blind);
        return model.Build();
    }

    /// <summary>A lined wall with openings. Its points are given by a place along it, a height and how far inside the shell they are.</summary>
    private void AddWall(ModelBuilder model, float from, float to, Rect2[] openings, Func<float, float, float, Vector3> at, Vector3 inward)
    {
        // Cut at every edge of an opening, and where the wall bends.
        float[] Cuts(float first, float last, Func<Rect2, float[]> edges, params float[] more) =>
            openings.SelectMany(edges).Concat(more).Append(first).Append(last).Where(c => c >= first && c <= last).Distinct().Order().ToArray();
        var along = Cuts(from, to, o => [o.Position.X, o.End.X]);
        var heights = Cuts(Floor, _shape.Ceiling, o => [o.Position.Y, o.End.Y], _shape.Bends);
        for (int i = 0; i + 1 < along.Length; i++)
            for (int j = 0; j + 1 < heights.Length; j++)
            {
                var middle = new Vector2(along[i] + along[i + 1], heights[j] + heights[j + 1]) / 2f;
                if (!openings.Any(o => o.HasPoint(middle)))
                    model.Face(at(along[i], heights[j], Lining), at(along[i + 1], heights[j], Lining),
                        at(along[i + 1], heights[j + 1], Lining), at(along[i], heights[j + 1], Lining), inward, Wall);
            }

        foreach (var opening in openings)
        {
            var (low, high) = (opening.Position, opening.End);
            Vector2[] corners = [low, new(high.X, low.Y), high, new(low.X, high.Y)];
            var centre = at(opening.GetCenter().X, opening.GetCenter().Y, Lining / 2f);
            for (int i = 0; i < 4; i++)
            {
                var (a, b) = (corners[i], corners[(i + 1) % 4]);
                var side = at((a.X + b.X) / 2f, (a.Y + b.Y) / 2f, Lining / 2f);
                model.Face(at(a.X, a.Y, 0f), at(b.X, b.Y, 0f), at(b.X, b.Y, Lining), at(a.X, a.Y, Lining), centre - side, Frame);
                // Rubber around the glass.
                model.Bar(at(a.X, a.Y, 0.01f), at(b.X, b.Y, 0.01f), 0.022f, Rubber);
            }
        }
    }
}
