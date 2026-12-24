using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// Railcar of class 810 (Vagonka Studénka M 152.0) and its trailer 010, both on two axles. From the maker's drawings: 13.97 m over
/// buffers, body 13.103 m, axles 8 m apart, buffers 1.06 m high, windows 1.316 m wide and 164 mm apart. The rest is measured on
/// these drawings, the livery on a photograph of 810 477-0. The trailer has no apron and is painted like the railcar.
/// </summary>
public partial class Class810Model : VehicleModel
{
    public const float Length = 13.97f;

    private const float WallBottom = 0.94f;
    private const float DoorBottom = 0.75f;
    private const float DoorFrom = 4.40f;
    private const float DoorTo = 5.55f;
    private const float CreamFrom = 1.32f;
    private const float CreamTo = 1.89f;
    private const float WindowBottom = 2.01f;
    private const float WindowTop = 2.85f;
    private const float WindowBar = 2.45f;

    private static readonly RailcarShell Shell = new(
        [new(1.50f, 3.04f), new(1.46f, 3.15f), new(1.32f, 3.25f), new(1.05f, 3.33f), new(0.60f, 3.40f), new(0f, 3.43f)],
        [new(0f, 0f), new(0.50f, 0.01f), new(0.95f, 0.05f), new(1.28f, 0.12f), new(1.42f, 0.20f), new(1.50f, 0.34f)],
        [new(0.34f, 6.44f), new(0.80f, 6.54f), new(1.95f, 6.55f), new(3.04f, 6.37f), new(3.43f, 6.49f)]);

    private static readonly Color Red = new("#922230");
    private static readonly Color Cream = new("#dcd9b4");
    private static readonly Color Roof = new("#b4b9aa");
    private static readonly Color Yellow = new("#dccb38");
    private static readonly Color Aluminium = new(0.76f, 0.77f, 0.76f);
    private static readonly Color Dark = new(0.14f, 0.14f, 0.15f);
    private static readonly Color Under = new(0.22f, 0.22f, 0.22f);
    private static readonly Color Glass = new(0.17f, 0.21f, 0.22f);
    private static readonly Color Plate = new("#c5402f");
    private static readonly Color White = new(0.92f, 0.92f, 0.90f);
    private static readonly Color Black = new(0.10f, 0.10f, 0.11f);

    private static readonly Mesh?[] Bodies = new Mesh?[2];
    private static Mesh? _axle;
    private readonly bool _isTrailer;

    public Class810Model(bool isTrailer)
    {
        _isTrailer = isTrailer;
        Assemble(Bodies[isTrailer ? 1 : 0] ??= BuildBody(isTrailer), _axle ??= RailcarShell.BuildAxle());
        AddText();
    }

    // Godot needs one without parameters.
    public Class810Model() : this(false)
    {
    }

    protected override CabShape? Cab => _isTrailer ? null : CabShape.Class810;

    /// <summary>For the inside of the cab, whose windscreens are flat.</summary>
    internal static (float Width, float Length) CabAt(float height) => (Shell.HalfWidth, Shell.ReachAt(0.6f, height));

    private static Mesh BuildBody(bool isTrailer)
    {
        var model = new ModelBuilder();
        Shell.AddRoof(model, Shell, -9f, 9f, _ => Roof);
        foreach (int side in new[] { -1, 1 })
            AddSide(model, side, isTrailer);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end, isTrailer);
        AddUnderframe(model, isTrailer);
        // Ventilators.
        foreach (float at in new[] { -0.25f, 3.0f, -3.4f })
        {
            model.Cylinder(At(0f, 3.40f, at), At(0f, 3.47f, at), 0.16f, Roof.Darkened(0.2f), 14);
            model.Cylinder(At(0f, 3.47f, at), At(0f, 3.50f, at), 0.26f, Roof.Darkened(0.1f), 14);
        }
        if (!isTrailer)
            foreach (int side in new[] { -1, 1 })
                model.Cylinder(At(side * 0.55f, 3.38f, 4.9f), At(side * 0.55f, 3.72f, 4.9f), 0.035f, new Color("#3f82b5"), 8);
        return model.Build();
    }

    private static void AddSide(ModelBuilder model, int side, bool isTrailer)
    {
        float half = Shell.HalfWidth;
        var way = At(side, 0f, 0f);
        void Wall(float from, float to, float bottom, float top, Color color, float? bottomTo = null) =>
            model.Face(At(side * half, bottom, from), At(side * half, bottomTo ?? bottom, to), At(side * half, top, to), At(side * half, top, from), way, color);
        Wall(-DoorFrom, DoorFrom, WallBottom, CreamFrom, Red);
        Wall(-DoorFrom, DoorFrom, CreamFrom, CreamTo, Cream);
        Wall(-DoorFrom, DoorFrom, CreamTo, Shell.Eave, Red);
        foreach (int end in new[] { -1, 1 })
        {
            // Lower at the door, with a slope before it.
            Wall(end * (DoorFrom - 0.22f), end * DoorFrom, WallBottom, WallBottom + 0.01f, Red, DoorBottom);
            Wall(end * DoorFrom, end * DoorTo, DoorBottom, Shell.Eave, Red);
            if (isTrailer)
            {
                Wall(end * DoorTo, end * 5.80f, DoorBottom, WallBottom, Red, WallBottom - 0.02f);
                Shell.AddCorner(model, side, end, DoorTo, WallBottom - 0.02f, CreamFrom, Red);
            }
            else
                Shell.AddCorner(model, side, end, DoorTo, DoorBottom, CreamFrom, Red);
            Shell.AddCorner(model, side, end, DoorTo, CreamFrom, CreamTo, Cream);
            Shell.AddCorner(model, side, end, DoorTo, CreamTo, Shell.Eave, Red);
        }

        var wall = SideWall(side, half);
        void Patch(float along, float height, float width, float tall, float proud, Color color) =>
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(side * along, height, proud / 2f)), new Vector3(width, tall, proud), color);
        for (int i = 0; i < 6; i++)
            RailcarShell.AddWindow(model, wall, side * (i - 2.5f) * 1.48f, WindowBottom, WindowTop, 1.316f, Aluminium, WindowBar);
        // A strip where the wall meets the frame, and the gutter.
        Patch(0f, 1.05f, 2f * DoorFrom, 0.012f, 0.012f, Red.Darkened(0.35f));
        model.Box(At(side * (half + 0.01f), Shell.Eave, 0f), new Vector3(0.03f, 0.03f, 12.1f), Red.Darkened(0.2f));

        foreach (int end in new[] { -1, 1 })
        {
            foreach (float at in new[] { 4.60f, 5.50f })
                Patch(end * at, (DoorBottom + Shell.Eave) / 2f, 0.02f, Shell.Eave - DoorBottom - 0.04f, 0.012f, Red.Darkened(0.5f));
            Patch(end * 5.05f, 2.97f, 0.90f, 0.02f, 0.012f, Red.Darkened(0.5f));
            RailcarShell.AddWindow(model, wall, side * end * 5.05f, WindowBottom, 2.80f, 0.48f, Dark, null, 0.10f);
            RailcarShell.AddWindow(model, wall, side * end * 5.80f, 2.03f, 2.97f, 0.45f, Dark, null, 0.10f);
            // Handle in the door, and the rail beside it.
            Patch(end * 5.33f, 1.32f, 0.07f, 0.34f, 0.03f, Aluminium);
            model.Bar(wall * new Vector3(side * end * 5.62f, 1.15f, 0.06f), wall * new Vector3(side * end * 5.62f, 1.93f, 0.06f), 0.03f, Aluminium);
            // Signs for the class.
            Patch(end * 4.86f, 1.46f, 0.14f, 0.16f, 0.008f, White);
            // Steps with yellow edges.
            foreach (var (height, reach) in new[] { (0.50f, 0.04f), (0.27f, 0.10f) })
            {
                model.Box(At(side * (1.34f + reach / 2f), height, end * 5.08f), new Vector3(0.24f + reach, 0.035f, 1.05f), Under);
                model.Box(At(side * (1.47f + reach), height, end * 5.08f), new Vector3(0.02f, 0.05f, 1.05f), height > 0.4f ? Yellow : Under);
            }
            foreach (float at in new[] { 4.60f, 5.55f })
                model.Bar(At(side * 1.34f, 0.27f, end * at), At(side * 1.34f, 0.80f, end * at), 0.035f, Under);
            if (!isTrailer)
            {
                // Mirror.
                float mirror = 6.02f;
                model.Bar(At(side * 1.50f, 2.62f, end * (mirror - 0.08f)), At(side * 1.70f, 2.62f, end * mirror), 0.025f, Dark);
                model.Bar(At(side * 1.50f, 2.15f, end * (mirror - 0.08f)), At(side * 1.70f, 2.15f, end * mirror), 0.025f, Dark);
                model.Box(At(side * 1.70f, 2.38f, end * mirror), new Vector3(0.17f, 0.40f, 0.09f), Dark);
            }
        }
        // Number and the board with the destination.
        Patch(-0.08f, 1.43f, 0.86f, 0.21f, 0.015f, Plate);
        Patch(-2.20f, 1.70f, 0.44f, 0.30f, 0.03f, Aluminium);
        Patch(-2.20f, 1.72f, 0.38f, 0.17f, 0.036f, White);
    }

    private static void AddEnd(ModelBuilder model, int end, bool isTrailer)
    {
        float half = Shell.HalfWidth, bottom = isTrailer ? WallBottom - 0.02f : 0.80f;
        void Panel(float from, float to, float low, float high, float proud, Color color) => Shell.AddEndPanel(model, end, from, to, low, high, proud, color);
        Panel(-half, half, bottom, CreamFrom, 0f, Red);
        Panel(-half, half, CreamFrom, CreamTo, 0f, Cream);
        Panel(-half, half, CreamTo, Shell.Eave, 0f, Red);
        Shell.AddGable(model, end, Red);
        if (!isTrailer)
            Shell.AddApron(model, end, 0.80f, 0.34f, 1.04f, DoorTo, Red, 0.10f, Yellow);
        // A strip under the roof, which the gable leans out of.
        Panel(-half, half, 3.01f, 3.05f, 0.015f, Red.Darkened(0.12f));

        var at = Shell.EndAt(end, 0f, 1.60f);
        foreach (int side in new[] { -1, 1 })
        {
            // Two windscreens.
            var (from, to) = side < 0 ? (-1.36f, -0.05f) : (0.05f, 1.36f);
            var (inner, outer) = side < 0 ? (-1.32f, -0.09f) : (0.09f, 1.32f);
            Panel(from, to, 2.00f, 2.97f, 0.006f, Dark);
            Panel(inner, outer, 2.04f, 2.93f, 0.012f, Glass);
            // Wipers hang from above, to the side of what the driver looks at.
            var foot = Shell.EndAt(end, side * 0.42f, 2.97f) * new Vector3(side * 0.42f, 2.97f, 0.04f);
            var tip = Shell.EndAt(end, side * 0.17f, 2.50f) * new Vector3(side * 0.17f, 2.50f, 0.04f);
            model.Bar(foot, tip, 0.02f, Black);
            model.Bar(tip + new Vector3(0f, 0.20f, 0f), tip - new Vector3(0f, 0.20f, 0f), 0.018f, Black);

            // A box with a white lamp inside and a red one outside.
            float reach = Shell.ReachAt(1.0f, 1.62f);
            model.Box(At(side * 0.99f, 1.62f, end * (reach - 0.03f)), new Vector3(0.66f, 0.30f, 0.22f), Cream);
            var front = EndWall(end, reach + 0.08f);
            ShunterParts.AddLamp(model, front, end, side * 0.83f, 1.63f, 0.115f, false);
            ShunterParts.AddLamp(model, front, end, side * 1.14f, 1.63f, 0.115f, true);
            // Foothold under the buffer.
            var frame = Shell.EndAt(end, side * 0.875f, 0.80f);
            ShunterParts.AddRail(model, isTrailer ? Under : Red.Lightened(0.1f), frame * new Vector3(side * 0.60f, 0.92f, 0.03f), frame * new Vector3(side * 0.60f, 0.74f, 0.16f), frame * new Vector3(side * 1.12f, 0.74f, 0.16f),
                frame * new Vector3(side * 1.18f, 0.92f, 0.03f));
        }
        // The oval glass of the upper lamps.
        var gable = Shell.EndAt(end, 0f, 3.22f);
        model.Slab(gable, Rounded(0.115f, new Vector2(0f, 3.22f), new Vector2(0.44f, 0.25f)), -0.04f, 0.03f, Dark);
        foreach (int side in new[] { -1, 1 })
            ShunterParts.AddLamp(model, gable, end, side * 0.10f, 3.22f, 0.085f, false);
        ShunterParts.AddEndGear(model, end, 6.53f, Length / 2f, 1.06f);
        if (isTrailer)
            model.Box(At(0f, 0.86f, end * 6.40f), new Vector3(2.5f, 0.16f, 0.20f), Under);
    }

    private static void AddUnderframe(ModelBuilder model, bool isTrailer)
    {
        // Closes the body from below.
        model.Box(At(0f, WallBottom + 0.02f, 0f), new Vector3(2.92f, 0.05f, 12.1f), Under);
        model.Box(At(0f, 0.82f, 0f), new Vector3(1.0f, 0.18f, 12.4f), Under);
        if (isTrailer)
        {
            model.Box(At(0f, 0.63f, 0f), new Vector3(2.5f, 0.50f, 2.52f), Under.Lightened(0.05f));
            foreach (int side in new[] { -1, 1 })
                foreach (float at in new[] { -0.63f, 0.63f })
                    model.Box(At(side * 1.255f, 0.63f, at), new Vector3(0.02f, 0.40f, 1.16f), Under.Lightened(0.12f));
            return;
        }
        // The engine lies between the axles, behind a red cover on both sides.
        model.Box(At(0f, 0.62f, 0.2f), new Vector3(2.5f, 0.46f, 3.2f), Dark);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, 1.45f);
            float X(float along) => side * along;
            model.Slab(wall, [new(X(2.10f), 0.96f), new(X(-1.75f), 0.96f), new(X(-1.60f), 0.42f), new(X(1.92f), 0.42f)], -0.10f, 0f, Red.Darkened(0.06f));
            model.Cylinder(wall * new Vector3(X(1.60f), 0.70f, -0.02f), wall * new Vector3(X(1.60f), 0.70f, 0.015f), 0.15f, Aluminium.Darkened(0.4f), 16, Dark);
            foreach (float at in new[] { -1.4f, 0.1f, 1.2f })
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3(X(at), 0.52f, 0.01f)), new Vector3(0.05f, 0.05f, 0.03f), Dark);
            model.Box(At(side * 1.15f, 0.62f, 2.72f), new Vector3(0.45f, 0.34f, 0.60f), new Color(0.42f, 0.41f, 0.37f));
            model.Box(At(side * 1.10f, 0.66f, -2.45f), new Vector3(0.50f, 0.46f, 0.85f), Under.Lightened(0.08f));
        }
        model.Cylinder(At(0.1f, 0.55f, -1.4f), At(0.1f, 0.45f, -3.8f), 0.06f, Dark, 8);
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.80f, 0f), 0.5f);
        string number = _isTrailer ? "010 123-8" : "810 477-0";
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, Shell.HalfWidth);
            float turn = Aside(side);
            AddCeskeDrahyLogo(wall * new Vector3(side * 2.95f, 1.61f, 0.012f), turn, 0.46f, Black);
            AddLabel(number, wall * new Vector3(side * -0.08f, 1.43f, 0.025f), turn, 0.16f, White, narrow);
            AddLabel(_isTrailer ? "Btax⁷⁸⁰" : "CZ-ČD 95 54 5 810 477-0", wall * new Vector3(side * -1.2f, 1.14f, 0.012f), turn, 0.075f, White, narrow);
            foreach (int end in new[] { -1, 1 })
                AddLabel("2", wall * new Vector3(side * end * 4.86f, 1.72f, 0.012f), turn, 0.26f, White, narrow);
        }
        foreach (int end in new[] { -1, 1 })
        {
            AddCeskeDrahyLogo(Shell.EndAt(end, 0f, 1.63f) * new Vector3(0f, 1.63f, 0.015f), Ahead(end), 0.34f, Black);
            AddLabel(number, Shell.EndAt(end, 0.95f, 1.39f) * new Vector3(-0.95f, 1.395f, 0.025f), Ahead(end), 0.12f, Black, narrow);
        }
    }
}
