using System;
using System.Linq;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// The outside of a light railcar on two axles: straight sides, an arched roof and ends that are bowed and lean. Heights are
/// above the rail top, lengths from the middle.
/// </summary>
/// <param name="Arch">The roof from the eave to the middle, as (metres across, height).</param>
/// <param name="Plan">How far an end is set back, as (metres across, metres), from the middle to the side.</param>
/// <param name="Nose">How far an end reaches, as (height, metres), from the bottom up.</param>
public sealed record RailcarShell(Vector2[] Arch, Vector2[] Plan, Vector2[] Nose)
{
    public const float AxleSpacing = 8f;
    private const float WheelRadius = 0.42f;
    private const float WheelCentre = 0.75f;

    private static readonly Color Dark = new(0.15f, 0.15f, 0.16f);
    private static readonly Color Frame = new(0.24f, 0.24f, 0.25f);
    private static readonly Color Steel = new(0.44f, 0.43f, 0.42f);
    private static readonly Color Rubber = new(0.10f, 0.10f, 0.11f);
    private static readonly Color Glass = new(0.17f, 0.21f, 0.22f);

    public float HalfWidth => Arch[0].X;
    public float Eave => Arch[0].Y;

    /// <summary>The value at a place on a line through points that go up or down in X.</summary>
    private static float On(Vector2[] line, float x)
    {
        for (int i = 0; i + 1 < line.Length; i++)
            if ((x - line[i].X) * (x - line[i + 1].X) <= 0f && line[i].X != line[i + 1].X)
                return Mathf.Lerp(line[i].Y, line[i + 1].Y, (x - line[i].X) / (line[i + 1].X - line[i].X));
        return Mathf.Abs(x - line[0].X) < Mathf.Abs(x - line[^1].X) ? line[0].Y : line[^1].Y;
    }

    /// <summary>How far from the middle the end is at a place on it.</summary>
    public float ReachAt(float across, float height) => On(Nose, height) - On(Plan, Mathf.Abs(across));

    /// <summary>For something on an end, seen from outside: X to the right, Y the height.</summary>
    public Transform3D EndAt(int end, float x, float height) => EndWall(end, ReachAt(x, height));

    /// <summary>A panel of an end that follows its shape.</summary>
    /// <param name="from">Its left or inner edge at a height, in metres across.</param>
    /// <param name="to">The other edge.</param>
    public void AddEndPanel(ModelBuilder model, int end, Func<float, float> from, Func<float, float> to, float bottom, float top, float proud, Color color)
    {
        var heights = Nose.Select(n => n.X).Where(h => h > bottom && h < top).Append(bottom).Append(top).Order().ToArray();
        var cuts = Plan.SelectMany(p => new[] { -p.X, p.X }).Append(-HalfWidth).Append(HalfWidth).Distinct().Order().ToArray();
        for (int j = 0; j + 1 < heights.Length; j++)
            for (int i = 0; i + 1 < cuts.Length; i++)
            {
                Vector3 Corner(float x, float height)
                {
                    float across = Mathf.Clamp(x, from(height), to(height));
                    return At(-end * across, height, end * (ReachAt(across, height) + proud));
                }
                var (a, b, c, d) = (Corner(cuts[i], heights[j]), Corner(cuts[i + 1], heights[j]), Corner(cuts[i + 1], heights[j + 1]), Corner(cuts[i], heights[j + 1]));
                if ((c - a).Cross(d - b).Length() > 1e-5f)
                    model.Face(a, b, c, d, At(0f, 0f, end), color);
            }
    }

    public void AddEndPanel(ModelBuilder model, int end, float from, float to, float bottom, float top, float proud, Color color) =>
        AddEndPanel(model, end, _ => from, _ => to, bottom, top, proud, color);

    /// <summary>The end under the arch of the roof.</summary>
    public void AddGable(ModelBuilder model, int end, Color color)
    {
        const int levels = 4;
        var cuts = Plan.Concat(Arch).Select(p => p.X).Distinct().Order().ToArray();
        foreach (int side in new[] { -1, 1 })
            for (int i = 0; i + 1 < cuts.Length; i++)
                for (int j = 0; j < levels; j++)
                {
                    Vector3 Corner(float across, int level)
                    {
                        float height = Mathf.Lerp(Eave, On(Arch, across), (float)level / levels);
                        return At(side * across, height, end * ReachAt(across, height));
                    }
                    var (a, b, c, d) = (Corner(cuts[i], j), Corner(cuts[i + 1], j), Corner(cuts[i + 1], j + 1), Corner(cuts[i], j + 1));
                    if ((c - a).Cross(d - b).Length() > 1e-5f)
                        model.Face(a, b, c, d, At(0f, 0.2f, end), color);
                }
    }

    /// <summary>The roof between two places, or up to the end if one of them is beyond it.</summary>
    /// <param name="colorAt">By the height.</param>
    public void AddRoof(ModelBuilder model, RailcarShell rear, float from, float to, Func<float, Color> colorAt)
    {
        foreach (int side in new[] { -1, 1 })
            for (int i = 0; i + 1 < Arch.Length; i++)
            {
                var (low, high) = (Arch[i], Arch[i + 1]);
                Vector3 Corner(Vector2 p, float along) => At(side * p.X, p.Y, Mathf.Clamp(along, -rear.ReachAt(p.X, p.Y), ReachAt(p.X, p.Y)));
                model.Face(Corner(low, from), Corner(low, to), Corner(high, to), Corner(high, from), At(side * (low.X + high.X) / 2f, 1.2f, 0f), colorAt((low.Y + high.Y) / 2f));
            }
    }

    /// <summary>The side from a place on it to the corner of an end.</summary>
    public void AddCorner(ModelBuilder model, int side, int end, float from, float bottom, float top, Color color)
    {
        var heights = Nose.Select(n => n.X).Where(h => h > bottom && h < top).Append(bottom).Append(top).Order().ToArray();
        for (int i = 0; i + 1 < heights.Length; i++)
        {
            Vector3 Corner(float height) => At(side * HalfWidth, height, end * ReachAt(HalfWidth, height));
            model.Face(At(side * HalfWidth, heights[i], end * from), Corner(heights[i]), Corner(heights[i + 1]), At(side * HalfWidth, heights[i + 1], end * from), At(side, 0f, 0f), color);
        }
    }

    /// <summary>The apron under an end, which gets narrower downwards, and its sides that rise to the body behind it.</summary>
    public void AddApron(ModelBuilder model, int end, float top, float bottom, float narrow, float behind, Color color, float edge = 0f, Color? edgeColor = null)
    {
        float Across(float height) => Mathf.Lerp(narrow, HalfWidth, (height - bottom) / (top - bottom));
        AddEndPanel(model, end, h => -Across(h), Across, bottom + edge, top, 0f, color);
        if (edge > 0f)
            AddEndPanel(model, end, h => -Across(h), Across, bottom, bottom + edge, 0f, edgeColor!.Value);
        foreach (int side in new[] { -1, 1 })
        {
            Vector3 Edge(float height) => At(side * Across(height), height, end * ReachAt(Across(height), height));
            // Bends where the front does.
            var heights = Nose.Select(n => n.X).Where(h => h > bottom + edge && h < top).Append(bottom).Append(bottom + edge).Append(top).Distinct().Order().ToArray();
            for (int i = 0; i + 1 < heights.Length; i++)
                model.Face(Edge(heights[i]), Edge(heights[i + 1]), At(side * HalfWidth, top, end * behind), Edge(heights[i]), At(side, -0.5f, 0f), color);
        }
        // Dark behind it.
        model.Box(At(0f, top - 0.05f, end * (behind + 0.25f)), new Vector3(2f * HalfWidth - 0.3f, 0.10f, 0.7f), Dark);
    }

    /// <summary>A window in a frame, with a hinged pane above if the height of its bar is given.</summary>
    public static void AddWindow(ModelBuilder model, Transform3D wall, float x, float bottom, float top, float width, Color frame, float? bar = null, float radius = 0.08f)
    {
        void Pane(float low, float high, float wide, float round, float proud, Color color) =>
            model.Slab(wall, Rounded(round, new Vector2(x, (low + high) / 2f), new Vector2(wide, high - low)), 0f, proud, color, false);
        Pane(bottom, top, width, radius, 0.010f, bar == null ? frame : Rubber);
        if (bar is not { } at)
        {
            Pane(bottom + 0.035f, top - 0.035f, width - 0.07f, radius - 0.02f, 0.016f, Glass);
            return;
        }
        Pane(bottom + 0.025f, top - 0.025f, width - 0.05f, radius - 0.02f, 0.014f, Glass);
        Pane(at, top - 0.01f, width - 0.02f, radius - 0.02f, 0.022f, frame);
        Pane(at + 0.045f, top - 0.05f, width - 0.10f, 0.03f, 0.028f, Glass);
    }

    /// <summary>One axle in its springs, with the brakes.</summary>
    public static Mesh BuildAxle()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            model.Cylinder(At(side * (WheelCentre - 0.07f), WheelRadius, 0f), At(side * (WheelCentre + 0.07f), WheelRadius, 0f), WheelRadius, Steel, 24);
            model.Cylinder(At(side * WheelCentre, WheelRadius, 0f), At(side * (WheelCentre + 0.075f), WheelRadius, 0f), WheelRadius - 0.07f, Dark, 24);
            // The box hangs in a cradle between two springs.
            model.Cylinder(At(side * 0.95f, WheelRadius, 0f), At(side * 1.24f, WheelRadius, 0f), 0.13f, Frame, 12, Steel);
            model.Box(At(side * 1.10f, 0.30f, 0f), new Vector3(0.22f, 0.07f, 0.98f), Frame);
            model.Box(At(side * 1.10f, 0.86f, 0f), new Vector3(0.24f, 0.10f, 1.30f), Frame);
            foreach (int end in new[] { -1, 1 })
            {
                for (int coil = 0; coil < 5; coil++)
                    model.Cylinder(At(side * 1.10f, 0.36f + coil * 0.09f, end * 0.33f), At(side * 1.10f, 0.41f + coil * 0.09f, end * 0.33f), 0.12f, Steel, 10);
                model.Bar(At(side * 1.10f, 0.30f, end * 0.52f), At(side * 1.10f, 0.88f, end * 0.62f), 0.06f, Frame);
                // Brake shoe and its hanger.
                model.Box(At(side * WheelCentre, 0.45f, end * 0.49f), new Vector3(0.12f, 0.30f, 0.07f), Frame);
                model.Bar(At(side * WheelCentre, 0.50f, end * 0.54f), At(side * WheelCentre, 0.90f, end * 0.62f), 0.06f, Frame);
                model.Bar(At(side * WheelCentre, 0.86f, end * 0.72f), At(side * WheelCentre, 0.14f, end * 0.56f), 0.04f, Dark);
            }
        }
        model.Cylinder(At(-WheelCentre, WheelRadius, 0f), At(WheelCentre, WheelRadius, 0f), 0.08f, Steel);
        model.Cylinder(At(0.18f, WheelRadius, 0f), At(0.48f, WheelRadius, 0f), 0.22f, Dark, 14);
        return model.Build();
    }

    /// <summary>Two rows of folds around the way to the next car of a unit.</summary>
    public static void AddBellows(ModelBuilder model, int end, float from, float to)
    {
        const int folds = 5;
        for (int i = 0; i < folds; i++)
        {
            float width = i % 2 == 0 ? 2.72f : 2.56f, height = i % 2 == 0 ? 2.36f : 2.24f;
            model.Box(At(0f, 2.09f, end * Mathf.Lerp(from, to, (i + 0.5f) / folds)), new Vector3(width, height, (to - from) / folds + 0.005f), i % 2 == 0 ? Rubber.Lightened(0.07f) : Rubber);
        }
        model.Box(At(0f, 0.80f, end * (from + to) / 2f), new Vector3(0.35f, 0.22f, to - from + 0.6f), Dark);
    }
}
