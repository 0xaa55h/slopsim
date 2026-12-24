using Godot;

namespace Slopsim;

/// <summary>
/// Sits on the ground point being looked at and carries an orthographic camera.
/// Hears from above that point, so trains get quieter when zoomed out.
/// WASD pans, the scroll wheel zooms, Q and E turn the view by 90 degrees.
/// </summary>
public partial class CameraRig : Node3D
{
    public const float TiltDegrees = 30f;
    public const float MinSize = 20f;
    public const float MaxSize = 1000f;

    // Far enough back that the near plane never cuts the ground at MaxSize.
    private const float CameraDistance = 1600f;
    // Metres above the ground the ears are, as a share of the view.
    private const float ListenerHeight = 0.5f;
    private const float ZoomStep = 1.15f;
    // Too small to see, as a share of the view.
    private const float Settled = 0.0002f;

    /// <summary>Screen heights panned per second.</summary>
    [Export] public float PanSpeed { get; set; } = 0.8f;
    [Export] public float Smoothing { get; set; } = 12f;

    /// <summary>Where the view is heading; the rig eases towards it.</summary>
    public Vector3 TargetFocus { get; private set; }
    /// <summary>Metres of view height the zoom is heading to.</summary>
    public float TargetSize { get; private set; } = 90f;

    private float _targetYaw = Mathf.Pi / 4f;
    private float _yaw = Mathf.Pi / 4f;
    private Camera3D _camera = null!;
    private readonly AudioListener3D _listener = new() { Name = "Listener" };
    private bool _isSettled;

    public override void _Ready()
    {
        float tilt = Mathf.DegToRad(TiltDegrees);
        _camera = new Camera3D
        {
            Name = "Camera",
            Projection = Camera3D.ProjectionType.Orthogonal,
            Size = TargetSize,
            Near = 1f,
            Far = CameraDistance * 2.5f,
            Position = new Vector3(0f, Mathf.Sin(tilt), Mathf.Cos(tilt)) * CameraDistance,
            Rotation = new Vector3(-tilt, 0f, 0f),
        };
        AddChild(_camera);
        Detail.Zoom(GetTree(), TargetSize);
        _camera.MakeCurrent();
        _listener.Position = Vector3.Up * TargetSize * ListenerHeight;
        AddChild(_listener);
        _listener.MakeCurrent();
        TargetFocus = Position;
        Rotation = new Vector3(0f, _yaw, 0f);
    }

    public override void _Process(double delta)
    {
        // Letters typed into a name must not move the map.
        bool isTyping = GetViewport().GuiGetFocusOwner() is LineEdit || Input.IsKeyPressed(Key.Ctrl);
        // Physical keys, so the WASD cluster works on any keyboard layout.
        var input = new Vector2(
            Axis(Key.A, Key.D),
            Axis(Key.W, Key.S));
        if (!isTyping)
            Pan(input.LimitLength(), (float)delta);

        bool moving = Position.DistanceTo(TargetFocus) > TargetSize * Settled
            || Mathf.Abs(_yaw - _targetYaw) > Settled || Mathf.Abs(_camera.Size - TargetSize) > TargetSize * Settled;
        // Writing even the same values would make the engine draw a new frame.
        if (!moving && _isSettled)
            return;
        _isSettled = !moving;

        float weight = !moving ? 1f : 1f - Mathf.Exp(-Smoothing * (float)delta);
        Position = Position.Lerp(TargetFocus, weight);
        _yaw = Mathf.Lerp(_yaw, _targetYaw, weight);
        Rotation = new Vector3(0f, _yaw, 0f);
        _camera.Size = Mathf.Lerp(_camera.Size, TargetSize, weight);
        Detail.Zoom(GetTree(), _camera.Size);
        _listener.Position = Vector3.Up * _camera.Size * ListenerHeight;
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        switch (@event)
        {
            case InputEventMouseButton { Pressed: true, ButtonIndex: MouseButton.WheelUp }:
                ZoomBy(-1);
                break;
            case InputEventMouseButton { Pressed: true, ButtonIndex: MouseButton.WheelDown }:
                ZoomBy(1);
                break;
            case InputEventKey { Pressed: true, PhysicalKeycode: Key.Q } key when !key.IsEcho():
                RotateQuarter(-1);
                break;
            case InputEventKey { Pressed: true, PhysicalKeycode: Key.E } key when !key.IsEcho():
                RotateQuarter(1);
                break;
        }
    }

    /// <summary>Pans in screen directions: +X is right, +Y is down.</summary>
    public void Pan(Vector2 direction, float delta)
    {
        // The tilt squashes depth on screen, so cover more ground to match sideways speed.
        float depthScale = 1f / Mathf.Sin(Mathf.DegToRad(TiltDegrees));
        var ground = new Vector3(direction.X, 0f, direction.Y * depthScale).Rotated(Vector3.Up, _targetYaw);
        var focus = TargetFocus + ground * (TargetSize * PanSpeed * delta);

        const float limit = TileGrid.HalfWorldSize;
        TargetFocus = new Vector3(
            Mathf.Clamp(focus.X, -limit, limit), 0f, Mathf.Clamp(focus.Z, -limit, limit));
    }

    /// <summary>Looks at another place at once, without panning there.</summary>
    /// <param name="size">Metres of view height, or null to keep them.</param>
    public void JumpTo(Vector3 focus, float? size = null)
    {
        if (size is { } wanted)
            _camera.Size = TargetSize = Mathf.Clamp(wanted, MinSize, MaxSize);
        Position = TargetFocus = focus;
        _isSettled = false;
    }

    /// <summary>Hands the view to another camera and stops listening to keys, or takes it back.</summary>
    public void SetActive(bool active)
    {
        ProcessMode = active ? ProcessModeEnum.Inherit : ProcessModeEnum.Disabled;
        if (active)
        {
            _camera.MakeCurrent();
            _listener.MakeCurrent();
        }
        else
        {
            // Then the other camera hears.
            _listener.ClearCurrent();
        }
    }

    /// <summary>Positive steps zoom out.</summary>
    public void ZoomBy(int steps) =>
        TargetSize = Mathf.Clamp(TargetSize * Mathf.Pow(ZoomStep, steps), MinSize, MaxSize);

    public void RotateQuarter(int quarters) => _targetYaw += quarters * Mathf.Pi / 2f;

    private static float Axis(Key negative, Key positive) =>
        (Input.IsPhysicalKeyPressed(positive) ? 1f : 0f) - (Input.IsPhysicalKeyPressed(negative) ? 1f : 0f);
}
