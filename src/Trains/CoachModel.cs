using System.Linq;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// Open coach Bpee237 of České dráhy, built by RÁBA Győr. Heights are above the rail top. Published
/// sizes: 24.5 m over buffers and bogie pivots 17.2 m apart (atlasvozu.cz); the bogie itself is marked
/// 2.50 m between axles. The rest is measured on photographs of 61 54 20-70 005, 019 and 030, with
/// the ten evenly spaced windows and the pivots as the scale.
/// </summary>
public partial class CoachModel : VehicleModel
{
    public const float Length = 24.5f;
    public const float PivotSpacing = 17.2f;
    private const float AxleSpacing = 2.5f;
    private const float WheelRadius = 0.46f;
    private const float WheelCentre = 0.75f;

    private const float HalfLength = 12f;
    private const float HalfWidth = 1.41f;
    private const float WallBottom = 0.98f;
    private const float WhiteTop = 1.79f;
    private const float StripeTop = 1.93f;
    private const float BlueTop = 3.14f;
    private const float Eave = 3.28f;
    private const float RoofTop = 4.05f;
    private const float EaveWidth = 1.385f;
    // How far the roof slopes down to the ends, and how round the corners are.
    private const float DomeLength = 0.75f;
    private const float CornerRadius = 0.15f;

    private const float WindowPitch = 1.906f;
    private const float DoorFrom = 10.80f;
    private const float DoorTo = 11.74f;
    private const float DoorBottom = 0.69f;

    private static readonly Color Dark = new("#232a58");
    private static readonly Color Light = new("#0085fc");
    private static readonly Color White = new(0.84f, 0.86f, 0.88f);
    private static readonly Color Black = new(0.09f, 0.09f, 0.10f);
    private static readonly Color Rubber = new(0.13f, 0.13f, 0.14f);
    private static readonly Color Underframe = new(0.19f, 0.19f, 0.20f);
    private static readonly Color Steel = new(0.40f, 0.40f, 0.41f);
    private static readonly Color Aluminium = new(0.78f, 0.80f, 0.82f);
    private static readonly Color Glass = new(0.15f, 0.19f, 0.21f);
    private static readonly Color Yellow = new(0.95f, 0.75f, 0.12f);
    private static readonly Color Red = new(0.85f, 0.12f, 0.10f);
    private static readonly Color Green = new(0.05f, 0.55f, 0.35f);

    private static Mesh? _bodyMesh;
    private static Mesh? _bogieMesh;

    public CoachModel()
    {
        Assemble(_bodyMesh ??= BuildBody(), _bogieMesh ??= BuildBogie());
        AddText();
    }

    /// <summary>
    /// A wall as someone standing beside it sees it: X to their right, Y up and Z towards them, from
    /// the middle of the coach.
    /// </summary>
    private static Transform3D Wall(int side) =>
        new(new Basis(At(0f, 0f, side), Vector3.Up, At(side, 0f, 0f)), At(side * HalfWidth, 0f, 0f));

    /// <summary>The same for an end, seen from outside.</summary>
    private static Transform3D EndWall(int end) =>
        new(new Basis(At(-end, 0f, 0f), Vector3.Up, At(0f, 0f, end)), At(0f, 0f, end * HalfLength));

    private static Color ColorAt(float height) =>
        height < WhiteTop ? White : height < StripeTop ? Dark : height < BlueTop ? Light : height < Eave ? White : Dark;

    private static Mesh BuildBody()
    {
        var model = new ModelBuilder();
        AddShell(model);
        foreach (int side in new[] { -1, 1 })
            AddSide(model, side);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end);
        AddRoof(model);
        AddUnderframe(model);
        return model.Build();
    }

    /// <summary>A place on the roof: up from the eave by an angle, at a distance along the coach.</summary>
    private static Vector3 OnRoof(float angle, float along, float proud = 0f) =>
        At(Mathf.Cos(angle) * (EaveWidth + proud), Eave + Mathf.Sin(angle) * (RoofTop - Eave + proud), along);

    private static void AddShell(ModelBuilder model)
    {
        const int roofPieces = 9, corners = 3;
        var levels = new[] { WallBottom, WhiteTop, StripeTop, BlueTop }.Select(h => (Height: h, Width: HalfWidth, Length: HalfLength))
            .Concat(Enumerable.Range(0, roofPieces + 1).Select(i =>
            {
                float angle = Mathf.Pi / 2f * i / roofPieces;
                return (Height: OnRoof(angle, 0f).Y, Width: Mathf.Cos(angle) * EaveWidth, Length: HalfLength - DomeLength * (1f - Mathf.Cos(angle)));
            })).ToArray();

        // A quarter of the outline at a level: along the side, round the corner, to the middle of the end.
        static Vector3[] Outline((float Height, float Width, float Length) level, int side, int end)
        {
            float radius = Mathf.Min(CornerRadius, level.Width);
            var corner = Enumerable.Range(0, corners + 1).Select(i =>
            {
                float angle = Mathf.Pi / 2f * i / corners;
                return At(side * (level.Width - radius + radius * Mathf.Cos(angle)), level.Height,
                    end * (level.Length - radius + radius * Mathf.Sin(angle)));
            });
            return [At(side * level.Width, level.Height, 0f), .. corner, At(0f, level.Height, end * level.Length)];
        }

        for (int i = 0; i + 1 < levels.Length; i++)
        {
            bool isTip = i + 2 == levels.Length;
            float height = levels[i].Height;
            foreach (int side in new[] { -1, 1 })
            {
                foreach (int end in new[] { -1, 1 })
                {
                    var low = Outline(levels[i], side, end);
                    var high = Outline(levels[i + 1], side, end);
                    for (int j = 0; j + 1 < low.Length; j++)
                    {
                        bool isEnd = j == low.Length - 2;
                        // Near the ridge the outline shrinks to a line.
                        if (isTip && isEnd && low[j].DistanceTo(low[j + 1]) < 0.01f)
                            continue;
                        var outward = low[j] + low[j + 1] - At(0f, 2f * height - 0.4f, j == 0 ? 0f : end * (HalfLength - 1f) * 2f);
                        model.Face(low[j], low[j + 1], high[j + 1], high[j], outward, isEnd ? Dark : ColorAt(height));
                    }
                }
            }
        }
    }

    private static void AddSide(ModelBuilder model, int side)
    {
        var wall = Wall(side);
        void Patch(float x, float y, float width, float height, float radius, float proud, Color color) =>
            model.Slab(wall, Rounded(radius, new Vector2(x, y), new Vector2(width, height)), 0f, proud, color);

        void Window(float x, float width)
        {
            const float middle = 2.495f, height = 0.93f, bar = 2.59f, frame = 0.045f;
            Patch(x, middle, width + 0.04f, height + 0.04f, 0.12f, 0.008f, Black);
            Patch(x, middle, width, height, 0.10f, 0.02f, Aluminium);
            float low = middle - height / 2f + frame, high = middle + height / 2f - frame;
            Patch(x, (low + bar) / 2f, width - 2f * frame, bar - low, 0.05f, 0.026f, Glass);
            Patch(x, (bar + frame + high) / 2f, width - 2f * frame, high - bar - frame, 0.05f, 0.026f, Glass);
        }

        for (int i = 0; i < 10; i++)
            Window((i - 4.5f) * WindowPitch, 1.23f);
        // The toilets are on the left.
        if (side < 0)
            foreach (int end in new[] { -1, 1 })
                Window(end * 10.05f, 0.61f);

        foreach (int end in new[] { -1, 1 })
        {
            // Beside the door the wall reaches further down.
            void Skirt(float from, float to, float bottom) => model.Box(At(side * (HalfWidth - 0.025f), (bottom + WallBottom) / 2f, side * end * (from + to) / 2f),
                new Vector3(0.05f, WallBottom - bottom, to - from), White);
            Skirt(10.62f, DoorFrom, 0.74f);
            Skirt(DoorTo, HalfLength - CornerRadius, 0.72f);

            float door = end * (DoorFrom + DoorTo) / 2f;
            const float top = 3.04f, middle = (top + DoorBottom) / 2f;
            Patch(door, middle, DoorTo - DoorFrom + 0.05f, top - DoorBottom + 0.03f, 0.03f, 0.012f, Black);
            Patch(door, middle, DoorTo - DoorFrom, top - DoorBottom, 0.03f, 0.025f, Dark);
            Patch(door, 2.43f, 0.40f, 0.94f, 0.12f, 0.03f, Black);
            Patch(door, 2.43f, 0.34f, 0.88f, 0.10f, 0.036f, Glass);
            foreach (float at in new[] { -0.17f, 0.17f })
                Patch(door + at, 1.60f, 0.05f, 0.18f, 0.01f, 0.03f, Black);
            // Gutter over the door, steps under it.
            Patch(door, 3.09f, 1.06f, 0.03f, 0.01f, 0.05f, Light);
            float along = side * door;
            foreach (var (height, width) in new[] { (0.60f, 0.12f), (0.36f, 0.24f) })
            {
                model.Box(At(side * 1.33f, height, along), new Vector3(width, 0.04f, 0.80f), Underframe);
                model.Box(At(side * (1.34f + width / 2f), height + 0.01f, along), new Vector3(0.03f, 0.05f, 0.80f), Yellow);
            }
            foreach (float at in new[] { -0.38f, 0.38f })
                model.Bar(At(side * 1.30f, 0.36f, along + at), At(side * 1.28f, 0.90f, along + at), 0.03f, Underframe);

            // Handrail and door buttons at the corner.
            float rail = end * 11.79f;
            model.Bar(wall * new Vector3(rail, 1.25f, 0.06f), wall * new Vector3(rail, 2.02f, 0.06f), 0.03f, White);
            foreach (float at in new[] { 1.25f, 2.02f })
                model.Bar(wall * new Vector3(rail, at, 0f), wall * new Vector3(rail, at, 0.07f), 0.03f, Steel);
            Patch(end * 11.83f, 1.55f, 0.06f, 0.06f, 0.025f, 0.02f, Green);
            Patch(end * 11.83f, 1.42f, 0.06f, 0.06f, 0.025f, 0.02f, Red);

            // The figure 2 for the class has a frame around it.
            float mark = end * ClassMarkAt(side);
            Patch(mark, 2.80f, 0.32f, 0.34f, 0.04f, 0.006f, White);
            Patch(mark, 2.80f, 0.29f, 0.31f, 0.03f, 0.01f, Light);
            Patch(mark, 2.42f, 0.32f, 0.36f, 0.04f, 0.006f, White);
            Patch(mark, 2.42f, 0.29f, 0.33f, 0.03f, 0.01f, Light);
            Patch(end * 10.45f, 1.52f, 0.20f, 0.20f, 0.02f, 0.012f, Aluminium);
        }

        // Air intake in the middle, and the destination display under the last window.
        Patch(0f, 1.36f, 0.87f, 0.42f, 0.03f, 0.012f, Aluminium);
        for (int i = 0; i < 9; i++)
            Patch(0f, 1.20f + i * 0.04f, 0.79f, 0.016f, 0.004f, 0.02f, Steel);
        Patch(8.58f, 1.65f, 0.72f, 0.40f, 0.02f, 0.014f, Aluminium);
        Patch(8.58f, 1.65f, 0.58f, 0.27f, 0.02f, 0.022f, new Color(0.17f, 0.14f, 0.11f));
    }

    private static float ClassMarkAt(int side) => side > 0 ? 10.03f : 9.46f;

    private static void AddEnd(ModelBuilder model, int end)
    {
        var wall = EndWall(end);
        void Patch(float x, float y, float width, float height, float radius, float proud, Color color) =>
            model.Slab(wall, Rounded(radius, new Vector2(x, y), new Vector2(width, height)), 0f, proud, color);

        // The door to the next coach, painted like the sides, with a narrow dark window.
        Patch(0f, 2.10f, 1.26f, 1.86f, 0.02f, 0.01f, Dark);
        Patch(0f, (1.2f + WhiteTop) / 2f, 0.84f, WhiteTop - 1.2f, 0.01f, 0.02f, White);
        Patch(0f, (StripeTop + 2.98f) / 2f, 0.84f, 2.98f - StripeTop, 0.01f, 0.02f, Light);
        Patch(-0.16f, 2.28f, 0.18f, 1.16f, 0.01f, 0.03f, Black);
        Patch(0.24f, 2.12f, 0.03f, 0.18f, 0.01f, 0.05f, White);
        // Footplate, folded up.
        Patch(0f, 1.43f, 0.92f, 0.50f, 0.04f, 0.10f, Underframe);

        // Rubber tubes around the passage; those of two coaches press against each other.
        const float radius = 0.15f, reach = Length / 2f - HalfLength - radius;
        foreach (int side in new[] { -1, 1 })
            model.Cylinder(wall * new Vector3(side * 0.74f, 1.12f, reach), wall * new Vector3(side * 0.74f, 3.02f, reach), radius, Rubber, 14);
        model.Cylinder(wall * new Vector3(-0.95f, 3.12f, reach), wall * new Vector3(0.95f, 3.12f, reach), radius, Rubber, 14, Black);
        Patch(0f, 3.12f, 1.8f, 0.24f, 0.02f, 0.08f, Rubber);

        foreach (int side in new[] { -1, 1 })
        {
            model.Cylinder(wall * new Vector3(side * 1.10f, 1.52f, 0f), wall * new Vector3(side * 1.10f, 1.52f, 0.04f), 0.11f, Black, 14,
                new Color(0.42f, 0.20f, 0.19f));
            Patch(side * 1.10f, 1.77f, 0.08f, 0.08f, 0.005f, 0.02f, Red);

            // Buffers with wide plates.
            const float across = 0.875f, height = 1.06f;
            model.Cylinder(wall * new Vector3(side * across, height, -0.35f), wall * new Vector3(side * across, height, 0.08f), 0.13f, Underframe);
            model.Cylinder(wall * new Vector3(side * across, height, 0.08f), wall * new Vector3(side * across, height, 0.21f), 0.09f, Steel);
            model.Slab(wall, Rounded(0.06f, new Vector2(side * across, height), new Vector2(0.62f, 0.36f)), 0.20f, 0.25f, Black);

            // Brake hoses and the heating cable.
            foreach (var (at, low) in new[] { (0.28f, 0.52f), (0.45f, 0.45f) })
            {
                model.Bar(wall * new Vector3(side * at, 0.98f, -0.02f), wall * new Vector3(side * at, low, 0.10f), 0.05f, Black);
                model.Bar(wall * new Vector3(side * at, low, 0.10f), wall * new Vector3(side * (at - 0.14f), low + 0.06f, 0.10f), 0.05f, Black);
            }
        }
        // Headstock and coupling.
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(0f, 1.02f, -0.2f)), new Vector3(2.5f, 0.32f, 0.36f), Underframe);
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(0f, 1.0f, 0.08f)), new Vector3(0.09f, 0.18f, 0.28f), Steel);
        model.Bar(wall * new Vector3(0f, 0.96f, 0.14f), wall * new Vector3(0f, 0.50f, 0.10f), 0.07f, Steel);
    }

    private static void AddRoof(ModelBuilder model)
    {
        foreach (int side in new[] { -1, 1 })
        {
            foreach (int end in new[] { -1, 1 })
            {
                // Louvres over the doors.
                for (int i = 0; i < 5; i++)
                {
                    float angle = 0.42f + i * 0.09f;
                    var inner = OnRoof(angle, 10.02f * end, 0.02f);
                    var outer = OnRoof(angle, 10.58f * end, 0.02f);
                    model.Bar(inner with { X = side * inner.X }, outer with { X = side * outer.X }, 0.05f, Black);
                }
            }
        }
        foreach (int end in new[] { -1, 1 })
            model.Cylinder(At(0f, RoofTop - 0.05f, end * 10.95f), At(0f, RoofTop + 0.08f, end * 10.95f), 0.28f, Dark.Lightened(0.15f), 16);
        foreach (float at in new[] { -6f, 0f, 6f })
            model.Box(At(0f, RoofTop + 0.01f, at), new Vector3(0.5f, 0.08f, 0.45f), Dark.Lightened(0.15f));
    }

    private static void AddUnderframe(ModelBuilder model)
    {
        // Closes the body from below.
        model.Box(At(0f, WallBottom - 0.02f, 0f), new Vector3(2.7f, 0.08f, 2f * HalfLength - 0.3f), Underframe);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = Wall(side);
            void Equipment(float from, float to, float bottom)
            {
                var size = new Vector3(to - from, WallBottom - 0.03f - bottom, 0.95f);
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3((from + to) / 2f, bottom + size.Y / 2f, -0.62f)), size, Underframe);
                // Lids.
                int lids = Mathf.Max(1, Mathf.RoundToInt(size.X / 0.75f));
                for (int i = 0; i < lids; i++)
                    model.Slab(wall, Rounded(0.02f, new Vector2(from + size.X * (i + 0.5f) / lids, bottom + size.Y / 2f),
                        new Vector2(size.X / lids - 0.08f, size.Y - 0.10f)), -0.16f, -0.13f, Underframe.Lightened(0.08f));
            }
            Equipment(-5.61f, -4.39f, 0.45f);
            Equipment(-4.09f, -1.91f, 0.45f);
            Equipment(-0.48f, 0.64f, 0.36f);
            Equipment(3.79f, 4.31f, 0.50f);
            Equipment(4.59f, 6.42f, 0.50f);
            // Air tank.
            model.Cylinder(wall * new Vector3(1.75f, 0.70f, -0.45f), wall * new Vector3(3.0f, 0.70f, -0.45f), 0.2f, Underframe.Lightened(0.05f), 14);
        }
    }

    private static Mesh BuildBogie()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            // The frame is lower in the middle, where the body rests on it.
            model.Box(At(side * 1.05f, 0.80f, 0f), new Vector3(0.16f, 0.16f, 3.3f), Underframe);
            model.Box(At(side * 1.08f, 0.40f, 0f), new Vector3(0.20f, 0.10f, 1.05f), Underframe);
            foreach (int end in new[] { -1, 1 })
                model.Bar(At(side * 1.08f, 0.40f, 0.5f * end), At(side * 1.08f, 0.76f, 0.56f * end), 0.08f, Underframe);
            model.Cylinder(At(side * 1.08f, 0.44f, 0f), At(side * 1.08f, 0.72f, 0f), 0.20f, Steel, 14);
            model.Cylinder(At(side * 1.08f, 0.55f, 0f), At(side * 1.08f, 0.61f, 0f), 0.24f, Underframe, 14);
            // Damper.
            model.Cylinder(At(side * 1.20f, 0.45f, 0.36f), At(side * 1.20f, 0.92f, 0.30f), 0.05f, Steel, 8);

            foreach (int axle in new[] { -1, 1 })
            {
                float at = axle * AxleSpacing / 2f;
                model.Cylinder(At(side * (WheelCentre - 0.07f), WheelRadius, at), At(side * (WheelCentre + 0.07f), WheelRadius, at), WheelRadius, Steel, 24);
                model.Cylinder(At(side * WheelCentre, WheelRadius, at), At(side * (WheelCentre + 0.075f), WheelRadius, at),
                    WheelRadius - 0.07f, Underframe, 24);
                // Axle box between two coil springs on a cradle.
                model.Box(At(side * 1.06f, 0.34f, at), new Vector3(0.20f, 0.07f, 0.78f), Underframe);
                model.Cylinder(At(side * 0.95f, WheelRadius, at), At(side * 1.20f, WheelRadius, at), 0.13f, Underframe.Lightened(0.08f), 12, Steel);
                foreach (float spring in new[] { -0.27f, 0.27f })
                    for (int coil = 0; coil < 4; coil++)
                        model.Cylinder(At(side * 1.06f, 0.39f + coil * 0.09f, at + spring), At(side * 1.06f, 0.44f + coil * 0.09f, at + spring), 0.11f, Steel, 10);
            }
        }
        foreach (int axle in new[] { -1, 1 })
        {
            float at = axle * AxleSpacing / 2f;
            model.Cylinder(At(-WheelCentre, WheelRadius, at), At(WheelCentre, WheelRadius, at), 0.08f, Steel);
            // Brake discs.
            foreach (int side in new[] { -1, 1 })
                model.Cylinder(At(side * 0.35f - 0.05f, WheelRadius, at), At(side * 0.35f + 0.05f, WheelRadius, at), 0.31f, Steel, 16);
        }
        model.Box(At(0f, 0.74f, 0f), new Vector3(2.0f, 0.22f, 0.5f), Underframe);
        return model.Build();
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.85f, 0f), 0.6f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = Wall(side);
            float turn = Aside(side);
            Vector3 Place(float x, float y) => wall * new Vector3(x, y, 0.03f);
            void Write(string text, float x, float y, float height, Font? font) =>
                AddLabel(text, Place(x, y), turn, height, Dark, font).HorizontalAlignment = HorizontalAlignment.Left;

            AddCeskeDrahyLogo(Place(-7.59f, 1.47f), turn, 0.54f, Dark);
            Write("České dráhy", -7.24f, 1.50f, 0.27f, narrow);
            Write("Národní dopravce", -7.24f, 1.28f, 0.10f, narrow);
            Write("CZ - ČD  61 54 20 - 70 019 - 2  Bpee²³⁷", -5.41f, 1.10f, 0.12f, null);
            foreach (int end in new[] { -1, 1 })
            {
                float mark = end * ClassMarkAt(side);
                AddLabel("2", Place(mark, 2.80f), turn, 0.27f, Colors.White, narrow);
                AddLabel("11–78", Place(mark, 2.42f), turn, 0.085f, Colors.White, narrow);
            }
        }
    }
}
