using System.Linq;
using Godot;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Ui;
using Environment = Godot.Environment;

namespace Slopsim.Trains;

public enum FilmShot { Cut, Cab, Chase, Side, Trackside, Drone }

/// <summary>Watches a train through a camera with perspective, from several places. Hides the rest of the interface meanwhile.</summary>
public partial class FilmView : Node3D
{
    private static readonly (string Name, string Help)[] Shots =
    [
        ("Střih", "Střídá všechny pohledy (1)"), ("Strojvedoucí", "Z kabiny lokomotivy (2)"), ("Za vlakem", "Zezadu shora (3)"),
        ("Z boku", "Jede vedle lokomotivy (4)"), ("U trati", "Čeká na vlak u koleje (5)"), ("Dron", "Krouží kolem vlaku (6)"),
    ];

    // What the first shot goes through, and for how many seconds.
    private static readonly (FilmShot Shot, float Seconds)[] Cuts =
        [(FilmShot.Trackside, 12f), (FilmShot.Chase, 8f), (FilmShot.Side, 9f), (FilmShot.Cab, 9f), (FilmShot.Drone, 10f)];

    private const int BarHeight = 42;
    // Where a camera beside the track may stand, in metres to the right, best first.
    private static readonly float[] Sidesteps = [7f, -7f, 11f, -11f, 16f, -16f];

    [Export] public FleetView Trains { get; set; } = null!;
    [Export] public SignalView Signals { get; set; } = null!;
    [Export] public TrackTool Tool { get; set; } = null!;
    [Export] public TrackPanel Panel { get; set; } = null!;
    [Export] public CameraRig Rig { get; set; } = null!;
    [Export] public DirectionalLight3D Sun { get; set; } = null!;
    [Export] public VegetationView Plants { get; set; } = null!;

    /// <summary>The train being watched, if any.</summary>
    public Train? Train { get; private set; }
    public FilmShot Shot { get; private set; }

    private FilmShot CurrentShot => Shot == FilmShot.Cut ? Cuts[_cut].Shot : Shot;

    private float _closeness;
    private readonly Camera3D _camera = new() { Name = "Camera", Near = 0.1f, Far = 5000f };
    private readonly CanvasLayer _overlay = new() { Name = "Overlay", Visible = false };
    private readonly Label _caption = new();
    private Choice _choice = null!;
    // The inside of the leading vehicle's cab, there only while the camera is.
    private CabModel? _cab;
    private (VehicleModel Model, bool IsRearFirst) _cabOf;
    private int _cut;
    private double _untilCut;
    private Vector3? _spot;
    private float _spotReach;
    private float _angle;

    public override void _Ready()
    {
        _camera.Environment = CreateDaylight();
        AddChild(_camera);
        AddChild(_overlay);
        CreateOverlay();
        Tool.FilmWanted += Start;
        Sun.LightCullMask &= ~CabModel.Layer;
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (Train == null || @event is not InputEventKey { Pressed: true } key || key.IsEcho())
            return;
        // By place, as the number row gives letters on a Czech keyboard.
        int number = (int)key.PhysicalKeycode - (int)Key.Key1;
        if (key.Keycode is Key.Escape or Key.K)
            Stop();
        else if (number >= 0 && number < Shots.Length)
            Show((FilmShot)number);
        else
            return;
        // Otherwise the tool would start the film again with the same key.
        GetViewport().SetInputAsHandled();
    }

    public override void _Process(double delta)
    {
        if (Train == null)
            return;
        if (!Trains.Fleet.Trains.ContainsKey(Train.Id))
        {
            Stop();
            return;
        }
        if (Shot == FilmShot.Cut && (_untilCut -= delta) <= 0)
        {
            _cut = (_cut + 1) % Cuts.Length;
            BeginCut();
        }
        _angle += (float)delta * 0.12f;
        _caption.Text = $"{Train.Name}: {InfoPanel.Describe(Train, Trains.Fleet.DistanceLeft(Train))}";
        var shot = CurrentShot;
        if (shot != FilmShot.Cab)
            LeaveCab();
        Aim(Train, shot);
    }

    public void Start(Train train)
    {
        Train = train;
        _cut = 0;
        SetFilming(true);
        Show(FilmShot.Cut);
        _camera.MakeCurrent();
    }

    public void Show(FilmShot shot)
    {
        Shot = shot;
        _choice.Show((int)shot);
        BeginCut();
    }

    public void Stop()
    {
        if (Train is { } train && Trains.Fleet.Trains.ContainsKey(train.Id))
            Rig.JumpTo(TrackMesher.ToWorld(Trains.Fleet.StancesOf(train)[0].Middle));
        Train = null;
        LeaveCab();
        SetFilming(false);
        SetDetail(0f);
    }

    private void SetFilming(bool filming)
    {
        _overlay.Visible = filming;
        Panel.Visible = !filming;
        Rig.SetActive(!filming);
        Tool.Visible = !filming;
        Trains.ShowsWarnings = !filming;
        Tool.ProcessMode = filming ? ProcessModeEnum.Disabled : ProcessModeEnum.Inherit;
        Signals.ShowsRoutes = !filming;
        // Seen from this near, things look afloat without shadows.
        Sun.ShadowEnabled = filming;
        Sun.DirectionalShadowMaxDistance = 220f;
        // Four, as is usual, would draw everything near twice more for a difference that is hard to see.
        Sun.DirectionalShadowMode = DirectionalLight3D.ShadowMode.Parallel2Splits;
    }

    /// <param name="closeness">How much nearer things look than with a usual lens, or 0 for no film.</param>
    private void SetDetail(float closeness)
    {
        _closeness = closeness;
        Detail.Film(GetTree(), closeness > 0f, closeness);
        Plants.FilmCloseness = closeness;
    }

    private void LeaveCab()
    {
        // It goes with its locomotive if that is removed.
        if (IsInstanceValid(_cab))
            _cab!.QueueFree();
        _cab = null;
    }

    /// <summary>Looks out through the windscreen from inside. False if the leading vehicle has no cab.</summary>
    private bool LookFromCab(Train train)
    {
        var leader = Trains.LeaderOf(train);
        if (_cab != null && (!IsInstanceValid(_cab) || _cabOf != leader))
            LeaveCab();
        if (_cab == null)
        {
            _cab = leader.Model.OpenCab(leader.IsRearFirst);
            _cabOf = leader;
        }
        if (_cab == null)
            return false;
        _camera.GlobalTransform = _cab.GlobalTransform * _cab.Eye;
        _camera.Fov = 60f;
        return true;
    }

    private void BeginCut()
    {
        _untilCut = Cuts[_cut].Seconds;
        _spot = null;
        // From beside the track the train is seen from afar through a long lens. Setting this takes a moment, which a cut hides.
        float closeness = CurrentShot == FilmShot.Trackside ? 3f : 1f;
        if (closeness != _closeness)
            SetDetail(closeness);
    }

    private void Aim(Train train, FilmShot shot)
    {
        var stances = Trains.Fleet.StancesOf(train);
        var (lead, last) = train.IsReversed ? (stances[^1], stances[0]) : (stances[0], stances[^1]);
        var leader = train.IsReversed ? train.Vehicles[^1] : train.Vehicles[0];
        float way = train.IsReversed ? -1f : 1f;
        var ahead = (lead.Front - lead.Rear).Normalized() * way;
        var astern = (last.Front - last.Rear).Normalized() * way;
        var head = lead.Middle;

        switch (shot)
        {
            case FilmShot.Cab:
                if (LookFromCab(train))
                    break;
                // A coach has no windscreen, so in front of it.
                var eye = head + ahead * (leader.Length / 2f + 0.2f);
                Look(eye, 3.4f, eye + ahead * 60f, 1.6f, 62f);
                break;
            case FilmShot.Chase:
                Look(last.Middle - astern * 30f + Right(astern) * 5f, 10f, last.Middle + astern * 22f, 1.5f, 50f);
                break;
            case FilmShot.Side:
                Look(head + Right(ahead) * 15f + ahead * 9f, 2.6f, head - ahead * 1.5f, 2.6f, 52f);
                break;
            case FilmShot.Drone:
                var centre = (lead.Middle + last.Middle) / 2f;
                float radius = Mathf.Max(34f, train.Length * 0.8f);
                Look(centre + Vector2.FromAngle(_angle) * radius, radius * 0.5f, centre, 2f, 45f);
                break;
            default:
                float away = _spot is { } known ? new Vector2(known.X, known.Z).DistanceTo(head) : float.PositiveInfinity;
                if (away > _spotReach + 60f)
                    away = ChooseSpot(train).DistanceTo(head);
                // Zooms in on a train far away.
                float wide = Mathf.Clamp(Mathf.RadToDeg(2f * Mathf.Atan(8f / away)), 12f, 60f);
                Look(new Vector2(_spot!.Value.X, _spot.Value.Z), _spot.Value.Y, head + ahead * 2f, 2.6f, wide);
                break;
        }
    }

    /// <summary>Picks a place beside the track where the train will soon pass, clear of other tracks and hills.</summary>
    private Vector2 ChooseSpot(Train train)
    {
        _spotReach = Mathf.Clamp(train.Speed * 6f, 40f, 170f);
        var (point, heading) = Trains.Fleet.PlaceAhead(train, _spotReach);
        var network = Trains.Fleet.Network;
        var places = Sidesteps.Select(s => point + TrackCurve.RightOf(heading) * s).ToList();
        var spot = places.Where(p => network.Find(p, 4f) == null && !network.Obstacles.Any(o => o.HasPoint(p)))
            .DefaultIfEmpty(places[0]).First();
        _spot = TrackMesher.ToWorld(spot, 1.9f + Ground.HeightAt(network, spot));
        return spot;
    }

    private void Look(Vector2 from, float height, Vector2 at, float atHeight, float fov)
    {
        _camera.LookAtFromPosition(TrackMesher.ToWorld(from, height), TrackMesher.ToWorld(at, atHeight));
        _camera.Fov = fov;
    }

    private static Vector2 Right(Vector2 ahead) => TrackCurve.RightOf(ahead.Angle());

    /// <summary>The camera from above never sees a horizon; this one does.</summary>
    public static Environment CreateDaylight()
    {
        Color horizon = new(0.72f, 0.80f, 0.87f);
        return new Environment
        {
            BackgroundMode = Environment.BGMode.Sky,
            Sky = new Sky
            {
                SkyMaterial = new ProceduralSkyMaterial
                {
                    SkyTopColor = new Color(0.25f, 0.46f, 0.74f), SkyHorizonColor = horizon,
                    GroundHorizonColor = horizon, GroundBottomColor = new Color(0.25f, 0.33f, 0.22f),
                },
            },
            AmbientLightSource = Environment.AmbientSource.Color,
            AmbientLightColor = new Color(0.78f, 0.86f, 1f),
            AmbientLightEnergy = 0.5f,
            // Hides the edge of the map.
            FogEnabled = true, FogLightColor = horizon, FogDensity = 0.0008f, FogSkyAffect = 0f,
        };
    }

    private void CreateOverlay()
    {
        var root = new Control { Theme = GameTheme.Create(), MouseFilter = Control.MouseFilterEnum.Ignore };
        root.SetAnchorsPreset(Control.LayoutPreset.FullRect);
        _overlay.AddChild(root);
        foreach (bool isTop in new[] { true, false })
        {
            var bar = new ColorRect { Color = Colors.Black, MouseFilter = Control.MouseFilterEnum.Ignore };
            bar.SetAnchorsPreset(isTop ? Control.LayoutPreset.TopWide : Control.LayoutPreset.BottomWide);
            (bar.OffsetTop, bar.OffsetBottom) = isTop ? (0f, (float)BarHeight) : (-BarHeight, 0f);
            root.AddChild(bar);
            if (isTop)
                continue;
            var row = Widgets.Spaced(new HBoxContainer { MouseFilter = Control.MouseFilterEnum.Ignore }, 10);
            row.SetAnchorsAndOffsetsPreset(Control.LayoutPreset.FullRect, Control.LayoutPresetMode.Minsize, 8);
            bar.AddChild(row);
            _caption.SizeFlagsHorizontal = Control.SizeFlags.ExpandFill;
            _caption.ClipText = true;
            row.AddChild(_caption);
            _choice = Widgets.TextChoice(row, "Shot", "", Shots.Select(s => s.Name), 0, i => Show((FilmShot)i), Shots.Select(s => s.Help).ToList());
            row.AddChild(Widgets.Text("LeaveFilm", "Zpět do hry", Stop, "Esc nebo K"));
        }
    }
}
