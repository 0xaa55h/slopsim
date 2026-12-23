using Godot;

namespace Slopsim;

/// <summary>Flat ground. Mirrors a <see cref="TileGrid"/> into a texture the ground shader reads.</summary>
public partial class Terrain : Node3D
{
    /// <summary>The texture is a little bright for a whole map of it.</summary>
    public static readonly Color GrassTint = new(0.76f, 0.80f, 0.74f);

    /// <summary>Decides where the map's tunnels are. The ground is all grass; <see cref="SetTile"/> can change it.</summary>
    [Export] public int Seed { get; set; } = 1;
    [Export] public ShaderMaterial Material { get; set; } = null!;

    public TileGrid Grid { get; } = new();

    public bool GridVisible
    {
        get => _gridVisible;
        set
        {
            _gridVisible = value;
            Material.SetShaderParameter("show_grid", value);
        }
    }

    // Graphics cards place textures on huge triangles too coarsely: seen from a camera low above
    // them, the ground would jump by centimetres with every frame.
    private const int Pieces = 64;

    // Tells the shader that a tile touches another type, so a border has to be drawn there.
    private const byte BorderFlag = 4;

    private readonly Image _tileImage = Image.CreateEmpty(TileGrid.Size, TileGrid.Size, false, Image.Format.R8);
    private ImageTexture _tileTexture = null!;
    private bool _gridVisible;
    private bool _textureOutdated;

    public override void _Ready()
    {
        _tileTexture = ImageTexture.CreateFromImage(_tileImage);
        Material.SetShaderParameter("tile_types", _tileTexture);
        Material.SetShaderParameter("grass_tint", GrassTint);
        Material.SetShaderParameter("map_tiles", TileGrid.Size);
        Material.SetShaderParameter("tile_size", TileGrid.TileSize);
        GridVisible = _gridVisible;

        AddChild(new MeshInstance3D
        {
            Name = "Ground",
            Mesh = new PlaneMesh
            {
                Size = new Vector2(TileGrid.WorldSize, TileGrid.WorldSize), SubdivideWidth = Pieces - 1, SubdivideDepth = Pieces - 1,
            },
            MaterialOverride = Material,
        });
    }

    public override void _Process(double delta)
    {
        // Upload once per frame however many tiles changed.
        if (!_textureOutdated)
            return;
        _tileTexture.Update(_tileImage);
        _textureOutdated = false;
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (@event is InputEventKey { Pressed: true, PhysicalKeycode: Key.G } key && !key.IsEcho())
            GridVisible = !GridVisible;
    }

    public void SetTile(Vector2I tile, GroundType type)
    {
        Grid.SetTile(tile, type);
        for (int y = tile.Y - 1; y <= tile.Y + 1; y++)
        {
            for (int x = tile.X - 1; x <= tile.X + 1; x++)
            {
                var near = new Vector2I(x, y);
                if (TileGrid.IsInside(near))
                    _tileImage.SetPixelv(near, Color.Color8(ShaderTile(near), 0, 0));
            }
        }
        _textureOutdated = true;
    }

    private byte ShaderTile(Vector2I tile)
    {
        var type = Grid.GetTile(tile);
        for (int y = Mathf.Max(0, tile.Y - 1); y <= Mathf.Min(TileGrid.Size - 1, tile.Y + 1); y++)
            for (int x = Mathf.Max(0, tile.X - 1); x <= Mathf.Min(TileGrid.Size - 1, tile.X + 1); x++)
                if (Grid.GetTile(new Vector2I(x, y)) != type)
                    return (byte)((byte)type | BorderFlag);
        return (byte)type;
    }
}
