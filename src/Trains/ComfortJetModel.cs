using System.Linq;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// Open second class coach Bmpz885 of České dráhy, a middle coach of the ComfortJet built by Siemens and
/// Škoda. Heights are above the rail top. From the maker's data sheet (class Bmpz1): 26.5 m over couplings,
/// body 25.98 m, 2.825 m wide, 4.05 m high, pivots 19 m and bogie axles 2.5 m apart, wheels of 0.92 m. The
/// rest is measured on a photograph of 73 54 20-90 307-3, straightened by its four axles and its roof.
/// </summary>
public partial class ComfortJetModel : VehicleModel
{
    public const float Length = 26.5f;
    public const float PivotSpacing = 19f;
    private const float AxleSpacing = 2.5f;
    private const float WheelRadius = 0.46f;
    private const float WheelCentre = 0.75f;

    private const float HalfLength = 12.99f;
    private const float HalfWidth = 1.4125f;
    private const float WallBottom = 0.98f;
    private const float WhiteTop = 1.76f;
    private const float StripeTop = 1.91f;
    private const float BlueTop = 3.25f;
    private const float Eave = 3.40f;
    private const float EaveWidth = 1.385f;
    private const float RoofTop = 4.05f;

    private const float WindowPitch = 1.9f;
    private const float Door = 12.05f;
    private const float DoorHalf = 0.56f;
    private const float SkirtBottom = 0.38f;

    private static readonly Color Dark = new("#232a58");
    // Sampled from the photograph: brighter than the dark blue of the older coaches.
    private static readonly Color DoorBlue = new("#1a3a7e");
    private static readonly Color Light = new("#1586e2");
    private static readonly Color White = new(0.88f, 0.89f, 0.88f);
    private static readonly Color Black = new(0.08f, 0.08f, 0.09f);
    private static readonly Color Rubber = new(0.11f, 0.11f, 0.12f);
    private static readonly Color Underframe = new(0.19f, 0.19f, 0.20f);
    private static readonly Color Steel = new(0.42f, 0.42f, 0.43f);
    private static readonly Color Bright = new(0.70f, 0.71f, 0.72f);
    private static readonly Color Glass = new(0.14f, 0.17f, 0.19f);
    private static readonly Color Edge = new(0.30f, 0.31f, 0.32f);
    private static readonly Color Red = new(0.85f, 0.12f, 0.10f);
    private static readonly Color Green = new(0.05f, 0.55f, 0.35f);
    private static readonly Color Amber = new(0.95f, 0.75f, 0.25f);

    // The skirts curve in under the coach, as (half width, height).
    private static readonly Vector2[] Skirt = [new(HalfWidth, 0.96f), new(1.40f, 0.82f), new(1.35f, 0.66f), new(1.26f, 0.51f), new(1.13f, SkirtBottom)];

    private static Mesh? _bodyMesh;
    private static Mesh? _bogieMesh;

    public ComfortJetModel()
    {
        Assemble(_bodyMesh ??= BuildBody(), _bogieMesh ??= BuildBogie());
        AddText();
    }

    /// <summary>A wall as someone standing beside it sees it: X to their right, Y up and Z towards them.</summary>
    private static Transform3D Wall(int side) =>
        new(new Basis(At(0f, 0f, side), Vector3.Up, At(side, 0f, 0f)), At(side * HalfWidth, 0f, 0f));

    /// <summary>The same for an end, seen from outside.</summary>
    private static Transform3D EndWall(int end) =>
        new(new Basis(At(-end, 0f, 0f), Vector3.Up, At(0f, 0f, end)), At(0f, 0f, end * HalfLength));

    /// <summary>A place on the roof, by the angle up from the eave.</summary>
    private static Vector2 OnRoof(float angle, float proud = 0f) =>
        // Flatter on top than a circle.
        new(Mathf.Pow(Mathf.Max(0f, Mathf.Cos(angle)), 0.8f) * (EaveWidth + proud), Eave + Mathf.Sin(angle) * (RoofTop - Eave + proud));

    private static Mesh BuildBody()
    {
        var model = new ModelBuilder();
        AddShell(model);
        foreach (int side in new[] { -1, 1 })
            AddSide(model, side);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end);
        AddUnderframe(model);
        return model.Build();
    }

    private static void AddShell(ModelBuilder model)
    {
        const int pieces = 10;
        var outline = new[] { WallBottom, WhiteTop, StripeTop, BlueTop }.Select(h => new Vector2(HalfWidth, h))
            .Concat(Enumerable.Range(0, pieces + 1).Select(i => OnRoof(Mathf.Pi / 2f * i / pieces))).ToArray();
        Color[] colors = [White, DoorBlue, Light, White];
        for (int i = 0; i + 1 < outline.Length; i++)
        {
            var (low, high) = (outline[i], outline[i + 1]);
            var color = i < colors.Length ? colors[i] : DoorBlue;
            foreach (int side in new[] { -1, 1 })
            {
                model.Face(At(side * low.X, low.Y, -HalfLength), At(side * low.X, low.Y, HalfLength), At(side * high.X, high.Y, HalfLength),
                    At(side * high.X, high.Y, -HalfLength), At(side * (high.Y - low.Y + 0.001f), low.X - high.X, 0f), color);
                foreach (int end in new[] { -1, 1 })
                    model.Face(At(0f, low.Y, end * HalfLength), At(side * low.X, low.Y, end * HalfLength), At(side * high.X, high.Y, end * HalfLength),
                        At(0f, high.Y, end * HalfLength), At(0f, 0f, end), Black);
            }
        }
        // Ribs along the roof.
        foreach (int side in new[] { -1, 1 })
            foreach (float angle in new[] { 0.25f, 0.40f, 0.56f, 0.74f, 0.95f, 1.2f })
            {
                var place = OnRoof(angle);
                model.Bar(At(side * place.X, place.Y, -HalfLength + 0.03f), At(side * place.X, place.Y, HalfLength - 0.03f), 0.03f, DoorBlue.Lightened(0.10f));
            }
    }

    private static void AddSide(ModelBuilder model, int side)
    {
        var wall = Wall(side);
        void Patch(float x, float y, float width, float height, float radius, float proud, Color color) =>
            model.Slab(wall, Rounded(radius, new Vector2(x, y), new Vector2(width, height)), 0f, proud, color);

        // Ten windows in one dark band.
        const float middle = 2.47f, tall = 0.86f;
        Patch(0f, middle, 18.75f, tall + 0.03f, 0.09f, 0.006f, Black);
        for (int i = 0; i < 10; i++)
        {
            float at = (i - 4.5f) * WindowPitch;
            Patch(at, middle, 1.48f, tall, 0.09f, 0.010f, Edge);
            Patch(at, middle, 1.44f, tall - 0.04f, 0.075f, 0.014f, Glass);
        }

        foreach (int end in new[] { -1, 1 })
        {
            float door = end * Door;
            const float bottom = 0.78f, top = 3.19f;
            // Under the door the body goes lower, down to a step that folds out.
            Vector3 Corner(float along, float height, float inset = 0f) => wall * new Vector3(end * along, height, -inset);
            model.Face(Corner(11.10f, 0.73f), Corner(HalfLength, 0.73f), Corner(HalfLength, WallBottom), Corner(11.0f, WallBottom), wall.Basis.Z, White);
            model.Face(Corner(11.28f, 0.53f, 0.07f), Corner(HalfLength, 0.53f, 0.07f), Corner(HalfLength, 0.72f), Corner(11.10f, 0.72f), wall.Basis.Z, White);
            model.Face(Corner(11.10f, 0.73f), Corner(11.28f, 0.53f, 0.07f), Corner(11.28f, 0.53f, 0.6f), Corner(11.0f, WallBottom, 0.6f), wall.Basis.X * -end, Underframe);
            Patch(door, (bottom + top) / 2f, 2f * DoorHalf + 0.07f, top - bottom + 0.05f, 0.03f, 0.008f, Black);
            Patch(door, (bottom + top) / 2f, 2f * DoorHalf, top - bottom, 0.02f, 0.018f, DoorBlue);
            Patch(door, 2.155f, 0.42f, 1.44f, 0.20f, 0.024f, Edge);
            Patch(door, 2.155f, 0.385f, 1.405f, 0.185f, 0.028f, Black);
            // Gutter over the door.
            Patch(door, 3.225f, 1.30f, 0.02f, 0.005f, 0.04f, Black);
            // The class in a frame, three rows of signs below it.
            Patch(door, 2.66f, 0.25f, 0.24f, 0.01f, 0.031f, Colors.White);
            Patch(door, 2.66f, 0.22f, 0.21f, 0.008f, 0.034f, Black);
            foreach (int half in new[] { -1, 1 })
                foreach (float at in new[] { 2.455f, 2.21f })
                {
                    Patch(door + half * 0.067f, at, 0.108f, 0.108f, 0.008f, 0.031f, Colors.White);
                    Patch(door + half * 0.067f, at, 0.088f, 0.088f, 0.006f, 0.034f, Black);
                    Patch(door + half * 0.067f, at, 0.045f, 0.055f, 0.012f, 0.037f, Colors.White);
                }
            Patch(door, 2.332f, 0.24f, 0.10f, 0.008f, 0.031f, Colors.White);
            Patch(door, 2.332f, 0.22f, 0.08f, 0.006f, 0.034f, Black);
            // Lock, buttons and the socket beside the door.
            Patch(door + 0.38f, 1.67f, 0.05f, 0.05f, 0.02f, 0.03f, Bright);
            float beside = end * 12.80f;
            Patch(beside, 1.44f, 0.13f, 0.34f, 0.02f, 0.008f, White.Darkened(0.12f));
            model.Cylinder(wall * new Vector3(beside, 1.54f, 0f), wall * new Vector3(beside, 1.54f, 0.022f), 0.045f, Green, 14);
            model.Cylinder(wall * new Vector3(beside, 1.42f, 0f), wall * new Vector3(beside, 1.42f, 0.022f), 0.045f, Bright, 14);
            Patch(beside, 1.12f, 0.14f, 0.22f, 0.02f, 0.03f, Black);
            Patch(beside, 1.14f, 0.09f, 0.14f, 0.02f, 0.05f, White);

            // Beside each bogie the wall hangs down in a lobe, where the damper is fixed.
            float lobe = end < 0 ? -8.83f : 9.43f;
            const int steps = 12;
            float Depth(int i) => WallBottom - 0.21f * Mathf.Pow(Mathf.Max(0f, Mathf.Sin(Mathf.Pi * i / steps)), 0.7f);
            float Along(int i) => lobe - 0.72f + 1.44f * i / steps;
            for (int i = 0; i < steps; i++)
                model.Face(wall * new Vector3(Along(i), Depth(i), 0f), wall * new Vector3(Along(i + 1), Depth(i + 1), 0f),
                    wall * new Vector3(Along(i + 1), WallBottom + 0.01f, 0f), wall * new Vector3(Along(i), WallBottom + 0.01f, 0f), wall.Basis.Z, White);
            Patch(end * 9.27f, 1.08f, 0.14f, 0.14f, 0.065f, 0.012f, Steel);
        }

        // Destination display on the left, brake indicator boxes on both sides.
        Patch(-10.18f, 2.48f, 0.68f, 0.41f, 0.02f, 0.014f, Edge);
        Patch(-10.18f, 2.48f, 0.60f, 0.33f, 0.01f, 0.020f, Black);
        for (int row = 0; row < 4; row++)
        {
            float width = new[] { 0.50f, 0.40f, 0.46f, 0.36f }[row];
            Patch(-10.18f + (row % 2 == 0 ? 0f : (row - 2f) * 0.05f), 2.59f - row * 0.072f, width, 0.034f, 0.004f, 0.023f, Amber);
        }
        Patch(-10.36f, 1.30f, 0.31f, 0.19f, 0.01f, 0.012f, Red);
        Patch(-10.36f, 1.30f, 0.20f, 0.09f, 0.01f, 0.020f, Red.Darkened(0.35f));
        Patch(10.85f, 1.55f, 0.24f, 0.26f, 0.01f, 0.012f, Black);
        Patch(10.85f, 1.25f, 0.26f, 0.18f, 0.01f, 0.012f, Red);
        Patch(-10.37f, 3.07f, 0.19f, 0.22f, 0.02f, 0.008f, Light.Darkened(0.12f));

        // Skirts over the equipment, cut back towards the bogies.
        const float skirtEnd = 7.62f;
        float End(int i) => skirtEnd - 0.42f * Mathf.Pow((float)i / (Skirt.Length - 1), 1.5f);
        void OnSkirt(float from, float to, int first, int last, Color color, float proud, float lean = 0f)
        {
            for (int i = first; i < last; i++)
            {
                var (high, low) = (Skirt[i], Skirt[i + 1]);
                Vector3 outward = At(side * (high.Y - low.Y), low.X - high.X, 0f), lift = outward.Normalized() * proud;
                Vector3 Point(Vector2 p, float along) => At(side * p.X, p.Y, side * along) + lift;
                model.Face(Point(low, from), Point(low, to), Point(high, to + lean), Point(high, from + lean), outward, color);
            }
        }
        for (int i = 0; i + 1 < Skirt.Length; i++)
        {
            var (high, low) = (Skirt[i], Skirt[i + 1]);
            model.Face(At(side * low.X, low.Y, -End(i + 1)), At(side * low.X, low.Y, End(i + 1)), At(side * high.X, high.Y, End(i)), At(side * high.X, high.Y, -End(i)),
                At(side * (high.Y - low.Y), low.X - high.X, 0f), White);
            foreach (int end in new[] { -1, 1 })
                model.Face(At(0f, low.Y, end * End(i + 1)), At(side * low.X, low.Y, end * End(i + 1)), At(side * high.X, high.Y, end * End(i)), At(0f, high.Y, end * End(i)),
                    At(0f, 0f, end), Underframe);
        }
        model.Face(At(0f, SkirtBottom, -End(4)), At(side * Skirt[^1].X, SkirtBottom, -End(4)), At(side * Skirt[^1].X, SkirtBottom, End(4)), At(0f, SkirtBottom, End(4)),
            Vector3.Down, Underframe);
        // Joint under the wall and between the lids.
        Patch(0f, 0.97f, 2f * skirtEnd, 0.014f, 0.003f, 0.004f, White.Darkened(0.55f));
        foreach (float at in new[] { -6.55f, -4.95f, -3.12f, -1.55f, 0.32f, 2.20f, 3.45f, 5.10f })
            OnSkirt(at - 0.007f, at + 0.007f, 0, Skirt.Length - 1, White.Darkened(0.4f), 0.003f);
        // An open recess, and grilles.
        OnSkirt(-3.95f, -3.35f, 1, 3, Black, 0.004f);
        foreach (float at in new[] { -1.05f, -0.42f })
        {
            OnSkirt(at - 0.27f, at + 0.27f, 1, 3, Black, 0.004f);
            for (int slat = 0; slat < 6; slat++)
                OnSkirt(at - 0.24f + slat * 0.09f, at - 0.22f + slat * 0.09f, 1, 3, Steel, 0.008f);
        }
    }

    private static void AddEnd(ModelBuilder model, int end)
    {
        var wall = EndWall(end);
        const float reach = Length / 2f - HalfLength;
        // A bellows of the size of the coach closes the gap to the next one; its folds are narrower than its frame.
        void Ring(float inset, float from, float to)
        {
            Vector2[] half = [new(HalfWidth - inset, 1.28f), new(HalfWidth - inset, BlueTop), .. Enumerable.Range(1, 7).Select(i => OnRoof(1.45f * i / 7f, -inset))];
            Vector2[] outline = [.. half, .. half.Reverse().Select(p => new Vector2(-p.X, p.Y))];
            model.Slab(wall, outline, from, to, Rubber);
        }
        Ring(0.03f, 0f, 0.05f);
        for (int fold = 0; fold < 3; fold++)
        {
            Ring(0.14f, 0.05f + fold * 0.062f, 0.075f + fold * 0.062f);
            Ring(0.08f, 0.075f + fold * 0.062f, 0.112f + fold * 0.062f);
        }
        // The passage, seen where no coach follows.
        void Patch(float x, float y, float width, float height, float radius, float from, float to, Color color) =>
            model.Slab(wall, Rounded(radius, new Vector2(x, y), new Vector2(width, height)), from, to, color);
        Patch(0f, 2.28f, 1.36f, 2.06f, 0.08f, 0.2f, reach - 0.012f, Rubber.Lightened(0.06f));
        Patch(0f, 2.27f, 1.10f, 1.98f, 0.04f, 0.2f, reach - 0.006f, Edge);
        foreach (int half in new[] { -1, 1 })
            Patch(half * 0.26f, 2.45f, 0.30f, 1.20f, 0.05f, 0.2f, reach - 0.002f, Glass);

        // Headstock, coupling and hoses under it.
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(0f, 1.05f, -0.115f)), new Vector3(2.6f, 0.36f, 0.25f), Underframe);
        model.Cylinder(wall * new Vector3(0f, 0.98f, -0.1f), wall * new Vector3(0f, 0.98f, 0.20f), 0.11f, Steel, 12);
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(0f, 0.98f, 0.20f)), new Vector3(0.34f, 0.24f, 0.08f), Steel);
        foreach (int side in new[] { -1, 1 })
        {
            const float across = 0.875f, height = 1.06f;
            model.Cylinder(wall * new Vector3(side * across, height, 0f), wall * new Vector3(side * across, height, 0.20f), 0.10f, Steel);
            model.Slab(wall, Rounded(0.06f, new Vector2(side * across, height), new Vector2(0.55f, 0.32f)), 0.20f, reach, Black);
            foreach (var (at, low) in new[] { (0.45f, 0.56f), (0.62f, 0.48f) })
            {
                model.Bar(wall * new Vector3(side * at, 0.95f, 0f), wall * new Vector3(side * at, low, 0.14f), 0.045f, Rubber);
                model.Bar(wall * new Vector3(side * at, low, 0.14f), wall * new Vector3(side * (at - 0.12f), low - 0.03f, 0.22f), 0.045f, Rubber);
            }
        }
    }

    private static void AddUnderframe(ModelBuilder model)
    {
        model.Box(At(0f, WallBottom - 0.02f, 0f), new Vector3(2.76f, 0.06f, 2f * HalfLength - 0.2f), Underframe);
        foreach (int end in new[] { -1, 1 })
            model.Box(At(0f, 0.76f, end * 12.15f), new Vector3(2.5f, 0.40f, 1.55f), Underframe);
    }

    private static Mesh BuildBogie()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            // The frame hangs low between the wheels and carries an air spring.
            foreach (int end in new[] { -1, 1 })
            {
                model.Box(At(side * 1.02f, 0.76f, end * 1.12f), new Vector3(0.18f, 0.14f, 1.25f), Underframe);
                model.Bar(At(side * 1.04f, 0.74f, end * 0.58f), At(side * 1.04f, 0.42f, end * 0.36f), 0.15f, Underframe);
            }
            model.Box(At(side * 1.05f, 0.40f, 0f), new Vector3(0.22f, 0.12f, 0.90f), Underframe);
            model.Cylinder(At(side * 1.02f, 0.62f, 0f), At(side * 1.02f, 0.70f, 0f), 0.27f, Rubber, 18);
            model.Cylinder(At(side * 1.02f, 0.70f, 0f), At(side * 1.02f, 0.84f, 0f), 0.31f, Rubber.Lightened(0.05f), 18);
            model.Cylinder(At(side * 1.02f, 0.84f, 0f), At(side * 1.02f, 0.94f, 0f), 0.26f, Underframe, 18);
            // Damper against swaying, along the coach.
            model.Cylinder(At(side * 1.27f, 0.46f, -0.42f), At(side * 1.27f, 0.58f, 0.25f), 0.055f, Underframe.Lightened(0.05f), 10);
            model.Cylinder(At(side * 1.27f, 0.58f, 0.25f), At(side * 1.27f, 0.64f, 0.62f), 0.032f, Bright, 8);
            model.Box(At(side * 1.22f, 0.70f, 0.68f), new Vector3(0.18f, 0.26f, 0.12f), White);

            foreach (int axle in new[] { -1, 1 })
            {
                float at = axle * AxleSpacing / 2f;
                model.Cylinder(At(side * (WheelCentre - 0.07f), WheelRadius, at), At(side * (WheelCentre + 0.07f), WheelRadius, at), WheelRadius, Steel, 24);
                model.Cylinder(At(side * WheelCentre, WheelRadius, at), At(side * (WheelCentre + 0.075f), WheelRadius, at),
                    WheelRadius - 0.07f, Underframe, 24);
                // Axle box with a spring on either side, and an upright damper.
                model.Box(At(side * 1.06f, 0.42f, at), new Vector3(0.24f, 0.20f, 0.66f), Underframe);
                model.Cylinder(At(side * 1.02f, WheelRadius, at), At(side * 1.21f, WheelRadius, at), 0.13f, Underframe.Lightened(0.06f), 14);
                foreach (float spring in new[] { -0.27f, 0.27f })
                {
                    model.Cylinder(At(side * 1.06f, 0.22f, at + spring), At(side * 1.06f, 0.33f, at + spring), 0.06f, Underframe, 10);
                    foreach (float coil in new[] { 0.52f, 0.61f, 0.70f })
                        model.Cylinder(At(side * 1.06f, coil, at + spring), At(side * 1.06f, coil + 0.07f, at + spring), 0.115f, Rubber.Lightened(0.06f), 12);
                }
                model.Cylinder(At(side * 1.24f, 0.52f, at + 0.05f), At(side * 1.24f, 0.86f, at - 0.05f), 0.035f, Bright, 8);
            }
        }
        foreach (int axle in new[] { -1, 1 })
        {
            float at = axle * AxleSpacing / 2f;
            model.Cylinder(At(-WheelCentre, WheelRadius, at), At(WheelCentre, WheelRadius, at), 0.08f, Steel);
            // Three brake discs on each axle.
            foreach (float disc in new[] { -0.38f, 0f, 0.38f })
                model.Cylinder(At(disc - 0.05f, WheelRadius, at), At(disc + 0.05f, WheelRadius, at), 0.31f, Steel, 16);
        }
        model.Box(At(0f, 0.70f, 0f), new Vector3(1.9f, 0.20f, 0.5f), Underframe);
        return model.Build();
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.88f, 0f), 0.5f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = Wall(side);
            float turn = Aside(side);
            Vector3 Place(float x, float y, float proud = 0.015f) => wall * new Vector3(x, y, proud);
            Label3D Write(string text, float x, float y, float height, Color color, HorizontalAlignment alignment = HorizontalAlignment.Left)
            {
                var label = AddLabel(text, Place(x, y), turn, height, color, narrow);
                label.HorizontalAlignment = alignment;
                return label;
            }

            AddCeskeDrahyLogo(Place(-7.92f, 1.475f), turn, 0.74f, Dark);
            Write("České dráhy", -7.58f, 1.47f, 0.27f, Light);
            Write("Národní dopravce", -7.58f, 1.26f, 0.115f, Dark);
            // Two colours in one word.
            Write("Comfort", 8.14f, 1.44f, 0.32f, Light, HorizontalAlignment.Right);
            Write("Jet", 8.14f, 1.44f, 0.36f, Dark);
            Write("CZ-ČD  73 54 20-90 307-3  Bmpz⁸⁸⁵", -4.15f, 1.07f, 0.12f, Black);
            foreach (int end in new[] { -1, 1 })
            {
                AddLabel("2", Place(end * Door, 2.66f, 0.038f), turn, 0.20f, Colors.White, narrow);
                AddLabel("11–117", Place(end * Door, 2.332f, 0.038f), turn, 0.065f, Colors.White, narrow);
            }
        }
    }
}
