using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Signals;

/// <summary>
/// One signal: mast, head and lights, drawn larger than life to stay readable. Local -Z is the
/// direction of trains, so the lights face +Z and the track is towards -X. Lights and numbers can
/// only be seen from the front. Sizes in here are before the whole is scaled by <see cref="Size"/>.
/// </summary>
public partial class SignalModel : Node3D
{
    private const float LampSpacing = 0.62f;
    private const float HeadWidth = 0.85f;
    private const float HeadDepth = 0.26f;
    private const float Front = HeadDepth / 2f + 0.02f;
    private const float HoodLength = 0.5f;
    /// <summary>Tall masts stand behind their heads.</summary>
    public const float MastDepth = -0.5f;
    /// <summary>From a beam's face to the middle of a head that hangs from it.</summary>
    public const float HangerDepth = 0.35f;
    private const float MastRadius = 0.12f;
    private const float UsualSize = 0.8f;
    // With less room above than this, heads stand low, like on real dwarf signals.
    private const float RoomForMast = 5f;

    private static readonly Color Black = new(0.06f, 0.06f, 0.07f);
    private static readonly Color Hood = new(0.11f, 0.11f, 0.12f);
    private static readonly Color Glass = new(0.2f, 0.22f, 0.24f);
    private static readonly Color Grey = new(0.52f, 0.56f, 0.59f);
    private static readonly Color Concrete = new(0.66f, 0.66f, 0.63f);
    private static readonly Color MastRed = new(0.82f, 0.1f, 0.1f);
    private static readonly Color MastWhite = new(0.95f, 0.95f, 0.95f);
    private static readonly Color BoardYellow = new(1f, 0.8f, 0.05f);
    private static readonly Color PlateBlue = new(0.1f, 0.25f, 0.75f);

    public SignalMount Mount { get; }
    /// <summary>The height of its highest solid part, as if it stood on the ground at full size.</summary>
    public float Top { get; private set; }
    /// <summary>What the model has to be scaled by.</summary>
    public float Size { get; }

    private float _bottom = float.PositiveInfinity;
    private readonly SignalPaint _paint;
    private readonly ModelBuilder _solid = new();
    private readonly List<(MeshInstance3D Lens, MeshInstance3D Halo, Color Color, Func<SignalAspect, Lamp> Read)> _lamps = [];
    private readonly MeshInstance3D[] _stripes = new MeshInstance3D[2];
    private SignalAspect? _shown;
    private Label3D? _speedNumber;
    private Label3D? _expectNumber;

    /// <param name="room">Metres up to a roof above it, if there is one.</param>
    /// <param name="isFaced">A main signal for the other direction stands at the same place.</param>
    public SignalModel(
        SignalType type, int speed, SignalPaint paint, SignalMount mount = SignalMount.Ground, float? room = null, bool isFaced = false)
    {
        (_paint, Mount) = (paint, mount);
        bool isLow = mount == SignalMount.Ground && room < RoomForMast;
        float head = isLow ? 1.1f : 3.4f;
        switch (type)
        {
            case SignalType.Entry:
                Mast(head, MainHead(head));
                if (!isLow)
                    // From behind it marks the end of the station.
                    Bands(MastDepth, 0.75f, 2.85f, isFaced ? Grey : BoardYellow, (0.5f, MastRed), (0.5f, MastWhite));
                NamePlate(head, MastRed);
                break;
            case SignalType.Exit:
            case SignalType.Route:
                // Also valid for shunting: white bands are half as long as the red.
                Mast(head, MainHead(head));
                if (!isLow)
                    Bands(MastDepth, 0.75f, 2.85f, Grey,
                        (0.25f, MastRed), (0.125f, MastWhite), (0.25f, MastRed), (0.125f, MastWhite), (0.25f, MastRed));
                NamePlate(head, MastRed);
                break;
            case SignalType.Block:
                Mast(head, Head(head, 0f, Yellow, Green, Red, White));
                if (!isLow)
                    Bands(MastDepth, 0.75f, 2.85f, Grey, (1f, MastWhite));
                NamePlate(head, MastWhite);
                break;
            case SignalType.Distant:
                float raised = isLow ? 2.2f : 3f;
                Mast(raised, Head(raised, 0f, Yellow, Green));
                CrossedPlate(raised - 0.8f, mount == SignalMount.Ground ? MastDepth + MastRadius + 0.02f : 0f);
                break;
            case SignalType.Repeater:
                Mast(isLow ? head : 3f, Head(isLow ? head : 3f, 0f, Yellow, Green, White));
                break;
            case SignalType.Shunting:
                Post(1.3f);
                Head(1.2f, 0f, White, Blue);
                Bands(0f, 0.35f, 1.15f, Grey, (0.5f, PlateBlue), (0.5f, MastWhite));
                break;
            case SignalType.EtcsStop:
                Marker(PlateBlue, SignalPaint.Yellow, MastRed, Blue, White);
                break;
            case SignalType.EtcsBlock:
                Marker(PlateBlue, SignalPaint.Yellow, MastWhite, Blue);
                break;
            case SignalType.EtcsLocation:
                Marker(MastWhite, Black, null);
                break;
            case SignalType.SpeedBoard:
                Post(2.7f);
                Board(new Vector2(0f, 2.3f), new Vector2(1.9f, 1.2f), Front - 0.03f, Black);
                Board(new Vector2(0f, 2.3f), new Vector2(1.78f, 1.08f), Front, MastWhite);
                Number(speed.ToString(), 2.3f, Black, 0.013f).Visible = true;
                break;
            case SignalType.SpeedWarning:
                Post(2.7f);
                Triangle(2.1f, Front - 0.03f, Black);
                Triangle(1.9f, Front, BoardYellow);
                Number((speed / 10).ToString(), 2.55f, Black, 0.012f).Visible = true;
                break;
        }
        if (mount != SignalMount.Ground)
            Hold();
        // The number above a main head needs room too.
        float highest = Top + (_expectNumber == null ? 0.1f : 0.65f);
        Size = mount == SignalMount.Ground && room is { } most ? Mathf.Min(UsualSize, most / highest) : UsualSize;
        Add(_solid.Build(), Vector3.Zero);
    }

    // Godot needs one to restore scripts; signals are only made in code.
    private SignalModel() : this(SignalType.Entry, 0, new SignalPaint()) { }

    public void Show(SignalAspect aspect)
    {
        if (_shown == aspect)
            return;
        _shown = aspect;
        foreach (var (lens, halo, color, read) in _lamps)
        {
            var lamp = read(aspect);
            lens.Visible = halo.Visible = lamp != Lamp.Off;
            if (lamp != Lamp.Off)
                (lens.MaterialOverride, halo.MaterialOverride) = _paint.For(color, lamp);
        }
        if (_speedNumber == null)
            return;
        var stripe = _paint.For(aspect.Speed == 60 ? SignalPaint.Yellow : SignalPaint.Green, Lamp.On).Lens;
        _stripes[0].Visible = aspect.Speed is 60 or 80 or 100;
        _stripes[1].Visible = aspect.Speed == 100;
        _stripes[0].MaterialOverride = _stripes[1].MaterialOverride = stripe;
        _speedNumber.Visible = aspect.Speed == 120;
        _expectNumber!.Visible = aspect.Expect120;
    }

    private static readonly (Color, Func<SignalAspect, Lamp>) Yellow = (SignalPaint.Yellow, a => a.UpperYellow);
    private static readonly (Color, Func<SignalAspect, Lamp>) Green = (SignalPaint.Green, a => a.Green);
    private static readonly (Color, Func<SignalAspect, Lamp>) Red = (SignalPaint.Red, a => a.Red);
    private static readonly (Color, Func<SignalAspect, Lamp>) White = (SignalPaint.White, a => a.White);
    private static readonly (Color, Func<SignalAspect, Lamp>) LowerYellow = (SignalPaint.Yellow, a => a.LowerYellow);
    private static readonly (Color, Func<SignalAspect, Lamp>) Blue = (SignalPaint.Blue, a => a.Blue);

    /// <summary>The head of signals that also show speeds. Returns the height of its top.</summary>
    private float MainHead(float bottom)
    {
        const float stripeRoom = 0.7f;
        float top = Head(bottom, stripeRoom, Yellow, Green, Red, White, LowerYellow);
        for (int i = 0; i < 2; i++)
            _stripes[i] = Add(new BoxMesh { Size = new Vector3(0.62f, 0.13f, 0.06f) }, new Vector3(0f, bottom + 0.48f - i * 0.25f, Front));
        _speedNumber = Number("12", bottom + 0.37f, SignalPaint.White, 0.01f);
        _expectNumber = Number("12", top + 0.3f, SignalPaint.Yellow, 0.01f);
        return top;
    }

    /// <summary>A head with lights listed from the top. Returns the height of its top.</summary>
    private float Head(float bottom, float roomBelow, params (Color Color, Func<SignalAspect, Lamp> Read)[] lamps)
    {
        float height = lamps.Length * LampSpacing + 0.2f + roomBelow;
        Include(bottom, bottom + height);
        var middle = new Vector2(0f, bottom + height / 2f);
        _solid.Slab(ModelBuilder.Rounded(0.3f, middle, new Vector2(HeadWidth, height)), -HeadDepth / 2f, HeadDepth / 2f, Black);
        // The housing behind is a little smaller.
        _solid.Slab(ModelBuilder.Rounded(0.24f, middle, new Vector2(HeadWidth - 0.16f, height - 0.16f)), -HeadDepth / 2f - 0.1f, 0f, Hood);
        for (int i = 0; i < lamps.Length; i++)
            AddLamp(bottom + height - 0.1f - (i + 0.5f) * LampSpacing, lamps[i].Color, lamps[i].Read);
        return bottom + height;
    }

    private void AddLamp(float height, Color color, Func<SignalAspect, Lamp> read)
    {
        AddHood(height);
        _solid.Cylinder(new Vector3(0f, height, 0f), new Vector3(0f, height, Front), 0.21f, Black, 12, Glass);
        // The lens bulges out of the front only. The halo is a flat glow, invisible from behind. It
        // hangs before the hood, which hides the lens from cameras above.
        var lens = Add(new SphereMesh { Radius = 0.21f, Height = 0.42f, RadialSegments = 12, Rings = 6 }, new Vector3(0f, height, Front - 0.03f));
        var halo = Add(new QuadMesh { Size = new Vector2(1.8f, 1.8f) }, new Vector3(0f, height, Front + HoodLength + 0.03f));
        lens.Visible = halo.Visible = false;
        _lamps.Add((lens, halo, color, read));
    }

    /// <summary>Keeps rain and sun off a lens: a tube open at the bottom, longest at the top.</summary>
    private void AddHood(float height)
    {
        const int pieces = 10;
        const float outer = 0.29f, inner = 0.255f, openFrom = -0.45f;
        Vector3 Edge(int i, float radius, bool isFar)
        {
            float angle = Mathf.Lerp(openFrom, Mathf.Pi - openFrom, i / (float)pieces);
            float length = Mathf.Lerp(0.16f, HoodLength, Mathf.Max(0f, Mathf.Sin(angle)));
            // It droops a little, so that water runs off.
            return new Vector3(Mathf.Cos(angle) * radius, height + Mathf.Sin(angle) * radius - (isFar ? length * 0.08f : 0f),
                HeadDepth / 2f + (isFar ? length : 0f));
        }
        for (int i = 0; i < pieces; i++)
        {
            var outward = Edge(i, outer, false) + Edge(i + 1, outer, false) - new Vector3(0f, 2f * height, HeadDepth);
            _solid.Face(Edge(i, outer, false), Edge(i + 1, outer, false), Edge(i + 1, outer, true), Edge(i, outer, true), outward, Hood);
            _solid.Face(Edge(i, inner, false), Edge(i + 1, inner, false), Edge(i + 1, inner, true), Edge(i, inner, true), -outward, Black);
            _solid.Face(Edge(i, outer, true), Edge(i + 1, outer, true), Edge(i + 1, inner, true), Edge(i, inner, true), Vector3.Back, Hood);
        }
    }

    /// <summary>A tall mast with rungs. An arm holds the head from below, a bent pipe from above.</summary>
    private void Mast(float headBottom, float headTop)
    {
        if (Mount != SignalMount.Ground)
            return;
        Vector3 On(float height, float depth = MastDepth) => new(0f, height, depth);
        float collar = headBottom + 0.75f;
        Foot(MastDepth);
        _solid.Cylinder(On(0f), On(collar), MastRadius, Grey);
        _solid.Cylinder(On(collar - 0.12f), On(collar + 0.06f), MastRadius + 0.05f, Grey);
        for (float height = 0.8f; height < collar - 0.2f; height += 0.38f)
            _solid.Bar(On(height) + new Vector3(-0.3f, 0f, 0f), On(height) + new Vector3(0.3f, 0f, 0f), 0.045f, Grey);
        _solid.Bar(On(headBottom + 0.3f), On(headBottom + 0.3f, 0f), 0.14f, Grey);

        const float pipe = 0.055f, bend = 0.26f;
        float over = headTop + 0.04f;
        var last = On(over - bend);
        _solid.Cylinder(On(collar), last, pipe, Grey, 8);
        for (int i = 1; i <= 4; i++)
        {
            float angle = Mathf.Pi / 2f * i / 4f;
            var next = On(over - bend + Mathf.Sin(angle) * bend, MastDepth + (1f - Mathf.Cos(angle)) * bend);
            _solid.Cylinder(last, next, pipe, Grey, 8);
            last = next;
        }
        _solid.Cylinder(last, On(headTop - 0.03f, 0f), pipe, Grey, 8);
    }

    /// <summary>A plain mast right behind what it carries.</summary>
    private void Post(float height)
    {
        if (Mount != SignalMount.Ground)
            return;
        Foot(0f);
        _solid.Cylinder(Vector3.Zero, new Vector3(0f, height, 0f), 0.09f, Grey);
    }

    private void Foot(float depth)
    {
        _solid.Box(new Vector3(0f, 0.12f, depth), new Vector3(0.75f, 0.3f, 0.6f), Concrete);
        _solid.Cylinder(new Vector3(0f, 0.27f, depth), new Vector3(0f, 0.42f, depth), 0.17f, Grey);
    }

    /// <summary>
    /// The board that tells what a signal at stop means, beside the mast, or beside the head of one
    /// without a mast. Its bands are given from the bottom as shares of its height.
    /// </summary>
    private void Bands(float mast, float bottom, float top, Color back, params (float Share, Color Color)[] bands)
    {
        // A lattice mast is thicker.
        float depth = Mount == SignalMount.Pole ? MastDepth + 0.30f : mast + MastRadius + 0.05f, side = -0.2f;
        if (Mount == SignalMount.Beam)
        {
            (bottom, top, depth, side) = (_bottom + 0.1f, Top - 0.1f, 0f, HeadWidth / 2f + 0.2f);
            _solid.Bar(new Vector3(0f, (bottom + top) / 2f, -0.05f), new Vector3(side, (bottom + top) / 2f, -0.05f), 0.06f, Grey);
        }
        _solid.Box(new Vector3(side, (bottom + top) / 2f, depth - 0.045f), new Vector3(0.26f, top - bottom, 0.03f), back);
        float height = top - bottom;
        foreach (var (share, color) in bands)
        {
            float length = share * height;
            _solid.Box(new Vector3(side, bottom + length / 2f, depth), new Vector3(0.26f, length, 0.06f), color);
            bottom += length;
        }
    }

    /// <summary>An ETCS board. Those that stop trains have a plate right above, and lights on top.</summary>
    private void Marker(Color board, Color arrow, Color? plate, params (Color Color, Func<SignalAspect, Lamp> Read)[] lamps)
    {
        const float middle = 2f;
        Post(plate == null ? 2.4f : 3.5f);
        Board(new Vector2(0f, middle), new Vector2(1.5f, 1.5f), Front, MastWhite);
        Board(new Vector2(0f, middle), new Vector2(1.38f, 1.38f), Front + 0.02f, board);
        // The arrow points at the track.
        _solid.Box(new Vector3(0.27f, middle, Front + 0.05f), new Vector3(0.55f, 0.32f, 0.1f), arrow);
        Slab(ModelBuilder.Rounded(0.02f, new(-0.545f, middle), new(0.005f, middle - 0.475f), new(0.005f, middle + 0.475f)), Front + 0.05f, arrow);
        if (plate is { } color)
        {
            Board(new Vector2(0f, middle + 1f), new Vector2(1.5f, 0.46f), Front, color);
            Head(middle + 1.28f, 0f, lamps);
        }
    }

    /// <summary>Hangs from the head.</summary>
    private void NamePlate(float headBottom, Color color) =>
        _solid.Slab(ModelBuilder.Rounded(0.05f, new Vector2(0f, headBottom - 0.14f), new Vector2(0.62f, 0.34f)), -0.03f, 0.03f, color);

    /// <summary>White with a black cross: the plate of a distant signal.</summary>
    private void CrossedPlate(float height, float depth)
    {
        var plate = new Vector2(0.8f, 0.9f);
        Include(height - plate.Y / 2f, height + plate.Y / 2f);
        _solid.Slab(ModelBuilder.Rounded(0.06f, new Vector2(0f, height), plate), depth, depth + 0.05f, MastWhite);
        foreach (int side in new[] { -1, 1 })
        {
            var corner = new Vector3(side * plate.X / 2f, plate.Y / 2f, 0f) * 0.86f;
            var middle = new Vector3(0f, height, depth + 0.05f);
            _solid.Bar(middle - corner, middle + corner, 0.09f, Black);
        }
    }

    /// <summary>A triangle standing on its tip.</summary>
    private void Triangle(float size, float depth, Color color)
    {
        float half = size * 0.435f;
        Slab(ModelBuilder.Rounded(0.08f, new(0f, 2.4f - half), new(size / 2f, 2.4f + half), new(-size / 2f, 2.4f + half)), depth, color);
    }

    private void Board(Vector2 centre, Vector2 size, float depth, Color color) =>
        Slab(ModelBuilder.Rounded(0.1f, centre, size), depth, color);

    private void Slab(Vector2[] outline, float depth, Color color)
    {
        Include(outline.Min(p => p.Y), outline.Max(p => p.Y));
        _solid.Slab(outline, depth - 0.04f, depth + 0.04f, color);
    }

    private void Include(float bottom, float top) => (_bottom, Top) = (Mathf.Min(_bottom, bottom), Mathf.Max(Top, top));

    /// <summary>Fixes everything to a catenary mast behind, or to a beam above.</summary>
    private void Hold()
    {
        if (Mount == SignalMount.Pole)
        {
            foreach (float height in new[] { _bottom + 0.3f, Top - 0.3f })
                _solid.Bar(new Vector3(0f, height, MastDepth), new Vector3(0f, height, 0f), 0.12f, Grey);
            return;
        }
        foreach (int side in new[] { -1, 1 })
        {
            var low = new Vector3(side * 0.22f, _bottom + 0.2f, -HangerDepth + 0.06f);
            _solid.Bar(low, low with { Y = Top + 0.5f }, 0.09f, Grey);
            foreach (float height in new[] { _bottom + 0.3f, Top - 0.3f })
                _solid.Bar(low with { Y = height }, new Vector3(low.X, height, 0f), 0.07f, Grey);
        }
    }

    private Label3D Number(string text, float height, Color color, float pixelSize)
    {
        var label = new Label3D
        {
            Text = text, Position = new Vector3(0f, height, Front + 0.06f), Modulate = color,
            FontSize = 64, OutlineSize = 0, PixelSize = pixelSize, Visible = false, DoubleSided = false,
        };
        AddChild(label);
        return label;
    }

    private MeshInstance3D Add(Mesh mesh, Vector3 position)
    {
        var part = new MeshInstance3D { Mesh = mesh, Position = position };
        AddChild(part);
        return part;
    }
}
