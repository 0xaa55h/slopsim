using System;
using System.Runtime.InteropServices;
using Godot;

namespace Slopsim;

public enum GroundType : byte
{
    Grass,
    Dirt,
    Rock,
}

/// <summary>
/// Ground type per tile, plus conversion between world metres and tiles.
/// Tiles describe the ground only. Anything placed on it uses world positions,
/// and may call <see cref="SnapToTile"/> if it wants to align.
/// </summary>
public sealed class TileGrid
{
    public const int Size = 1024;
    public const float TileSize = 4f;
    public const float WorldSize = Size * TileSize;
    public const float HalfWorldSize = WorldSize / 2f;

    private readonly GroundType[] _tiles = new GroundType[Size * Size];

    public static bool IsInside(Vector2I tile) =>
        tile.X >= 0 && tile.Y >= 0 && tile.X < Size && tile.Y < Size;

    /// <summary>May return a tile outside the map; check with <see cref="IsInside"/>.</summary>
    public static Vector2I WorldToTile(Vector3 world) => new(
        Mathf.FloorToInt((world.X + HalfWorldSize) / TileSize),
        Mathf.FloorToInt((world.Z + HalfWorldSize) / TileSize));

    /// <summary>Centre of the tile, at ground height.</summary>
    public static Vector3 TileToWorld(Vector2I tile) => new(
        (tile.X + 0.5f) * TileSize - HalfWorldSize,
        0f,
        (tile.Y + 0.5f) * TileSize - HalfWorldSize);

    /// <summary>Moves a position to its tile's centre, keeping its height.</summary>
    public static Vector3 SnapToTile(Vector3 world) =>
        TileToWorld(WorldToTile(world)) with { Y = world.Y };

    public GroundType GetTile(Vector2I tile) => _tiles[IndexOf(tile)];

    public void SetTile(Vector2I tile, GroundType type) => _tiles[IndexOf(tile)] = type;

    /// <summary>One byte per tile, row by row.</summary>
    public byte[] ToBytes() => MemoryMarshal.AsBytes<GroundType>(_tiles).ToArray();

    private static int IndexOf(Vector2I tile)
    {
        if (!IsInside(tile))
            throw new ArgumentOutOfRangeException(nameof(tile), tile, "Tile is outside the map.");
        return tile.Y * Size + tile.X;
    }
}
