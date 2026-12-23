using Godot;

namespace Slopsim.Ui;

/// <summary>A plain face with one lit and one shaded edge, raised or, with the two swapped, sunken.</summary>
[GlobalClass]
public partial class Bevel : StyleBox
{
    public Color Face { get; init; }
    public Color Lit { get; init; }
    public Color Shade { get; init; }

    public override void _Draw(Rid toCanvasItem, Rect2 rect)
    {
        RenderingServer.CanvasItemAddRect(toCanvasItem, rect, Face);
        var (at, size) = (rect.Position, rect.Size);
        RenderingServer.CanvasItemAddRect(toCanvasItem, new Rect2(at, size.X, 1f), Lit);
        RenderingServer.CanvasItemAddRect(toCanvasItem, new Rect2(at, 1f, size.Y), Lit);
        RenderingServer.CanvasItemAddRect(toCanvasItem, new Rect2(at.X, rect.End.Y - 1f, size.X, 1f), Shade);
        RenderingServer.CanvasItemAddRect(toCanvasItem, new Rect2(rect.End.X - 1f, at.Y, 1f, size.Y), Shade);
    }

    public Bevel With(float sideways, float upright)
    {
        ContentMarginLeft = ContentMarginRight = sideways;
        ContentMarginTop = ContentMarginBottom = upright;
        return this;
    }
}
