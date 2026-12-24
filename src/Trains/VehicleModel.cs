using Godot;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>What a vehicle looks like on the track: a body across two bogies.</summary>
public abstract partial class VehicleModel : Node3D
{
    protected Node3D Body { get; } = new() { Name = "Body" };
    // Metres up to which logos and lettering can be made out.
    private const float TextSeen = 280f;

    private readonly MeshInstance3D _frontBogie = new() { Name = "FrontBogie" };
    private readonly MeshInstance3D _rearBogie = new() { Name = "RearBogie" };

    protected void Assemble(Mesh body, Mesh bogie)
    {
        _frontBogie.Mesh = _rearBogie.Mesh = bogie;
        Body.AddChild(new MeshInstance3D { Mesh = body });
        AddChild(Body);
        AddChild(_frontBogie);
        AddChild(_rearBogie);
    }

    /// <summary>What its cabs are like inside, or null if it has none.</summary>
    protected virtual CabShape? Cab => null;

    /// <summary>The same for driving backwards. A single cab has the front wall for one way and the back wall for the other.</summary>
    protected virtual CabShape? RearCab => Cab;

    /// <summary>Fits the inside of a cab into the front or the rear end. Null if there is no cab.</summary>
    public CabModel? OpenCab(bool atRear)
    {
        if ((atRear ? RearCab : Cab) is not { } shape)
            return null;
        var cab = new CabModel(shape) { Rotation = new Vector3(0f, atRear ? Mathf.Pi : 0f, 0f) };
        Body.AddChild(cab);
        return cab;
    }

    /// <summary>Puts each bogie on its own spot of track and the body across them.</summary>
    public virtual void Stand(Stance stance, bool underWire)
    {
        _frontBogie.Transform = OnRail(stance.Front, stance.FrontHeading);
        _rearBogie.Transform = OnRail(stance.Rear, stance.RearHeading);
        Body.Transform = OnRail(stance.Middle, (stance.Front - stance.Rear).Angle());
    }

    private static Transform3D OnRail(Vector2 position, float heading) =>
        TrackMesher.Place(new TrackCurve(position, heading, 0f, 0f), 0f, 0f, TrackView.RailTop);

    // Turned to be read from the front (1) or rear (-1), and from the right (1) or left (-1).
    protected static float Ahead(int way) => way > 0 ? Mathf.Pi : 0f;
    protected static float Aside(int way) => way * Mathf.Pi / 2f;

    protected Label3D AddLabel(string text, Vector3 position, float turn, float height, Color color, Font? font = null)
    {
        var label = new Label3D
        {
            Text = text, Position = position, Rotation = new Vector3(0f, turn, 0f), Modulate = color, FontSize = 64, OutlineSize = 0,
            PixelSize = height / 64f, DoubleSided = false,
            TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
        };
        if (font != null)
            label.Font = font;
        Body.AddChild(Detail.Within(label, TextSeen));
        return label;
    }

    /// <summary>The logo of České dráhy.</summary>
    protected void AddCeskeDrahyLogo(Vector3 position, float turn, float width, Color color)
    {
        var logo = GD.Load<Texture2D>("res://icons/cd_logo.svg");
        Body.AddChild(Detail.Within(new Sprite3D
        {
            Texture = logo, Position = position, Rotation = new Vector3(0f, turn, 0f), PixelSize = width / logo.GetWidth(), Modulate = color,
            DoubleSided = false, TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
        }, TextSeen));
    }

    /// <summary>The logo of ČD Cargo: two brackets, each of its own colour.</summary>
    protected void AddCargoLogo(Vector3 position, float turn, float width, Color left, Color right)
    {
        foreach (var (half, color) in new[] { ("left", left), ("right", right) })
        {
            var logo = GD.Load<Texture2D>($"res://icons/cdc_logo_{half}.svg");
            Body.AddChild(Detail.Within(new Sprite3D
            {
                Texture = logo, Position = position, Rotation = new Vector3(0f, turn, 0f), PixelSize = width / logo.GetWidth(), Modulate = color,
                DoubleSided = false, TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
            }, TextSeen));
        }
    }

    protected static FontVariation Lettering(Vector2 along, float bold) => new()
    {
        BaseFont = ThemeDB.FallbackFont, VariationEmbolden = bold,
        VariationTransform = new Transform2D(along, new Vector2(0f, 1f), Vector2.Zero),
    };
}
