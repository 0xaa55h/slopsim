using System;
using System.Linq;
using Godot;
using Slopsim.Signals;

namespace Slopsim.Ui;

/// <summary>Type and speed of a signal: of the next one to place, or of one that stands already.</summary>
public sealed class SignalSettings
{
    // In the order of the enum.
    private static readonly (string Icon, string Name)[] Types =
    [
        ("signal_entry", "Vjezdové návěstidlo"), ("signal_exit", "Odjezdové návěstidlo"), ("signal_route", "Cestové návěstidlo"),
        ("signal_block", "Oddílové návěstidlo"), ("signal_distant", "Předvěst"), ("signal_repeater", "Opakovací předvěst"),
        ("signal_shunting", "Seřaďovací návěstidlo"), ("etcs_stop", "Stop značka ETCS"), ("etcs_block", "Oddílová stop značka ETCS"),
        ("etcs_location", "Lokalizační značka ETCS"), ("speed_board", "Rychlostník"), ("speed_warning", "Předvěstník"),
    ];

    private static readonly int[] LightSpeeds = [0, .. TrackSignal.LightSpeeds];
    private const float TitleWidth = 56f;
    private const int LeastBoardSpeed = 30;
    private const int GreatestBoardSpeed = 200;

    /// <summary>The player has changed something.</summary>
    public event Action? Changed;

    public SignalType Type { get; private set; }

    /// <summary>The speed in km/h, or 0 where the type has none or it is left to the switches.</summary>
    public int Speed => TrackSignal.IsSpeedBoard(Type) ? _boardSpeed : TrackSignal.CanShowSpeed(Type) ? _lightSpeed : 0;

    /// <summary>Whether it is to hang from the catenary's masts.</summary>
    public bool IsHung { get; private set; }

    private readonly Choice _types;
    private readonly Choice _mounts;
    private readonly Choice _lights;
    private readonly HBoxContainer _board;
    private readonly Label _boardText = new() { CustomMinimumSize = new Vector2(64, 0), HorizontalAlignment = HorizontalAlignment.Center };
    private readonly Label _none = Widgets.Note("Rychlost se u tohoto typu nenastavuje");
    private readonly Label _etcs = Widgets.Note($"  Nad {Interlocking.MostWithoutEtcs} km/h jen na kolejích s ETCS");
    private int _lightSpeed;
    private int _boardSpeed = 80;

    /// <param name="prefix">Comes before the names of the buttons.</param>
    public SignalSettings(Container parent, string prefix, int columns)
    {
        _types = Widgets.IconChoice(parent, $"{prefix}Signal", Types, columns, 34, i => Change(() => Type = (SignalType)i));
        var row = new HBoxContainer { CustomMinimumSize = new Vector2(0, Widgets.RowHeight) };
        parent.AddChild(row);
        _lights = Widgets.TextChoice(row, $"{prefix}SignalSpeed", "Rychlost", LightSpeeds.Select(s => s == 0 ? "Podle výhybek" : s.ToString()), 0,
            i => Change(() => _lightSpeed = LightSpeeds[i]), titleWidth: TitleWidth);
        _lights.Root.TooltipText = "Rychlost v úseku za návěstidlem";
        _board = Widgets.Spaced(new HBoxContainer(), 2);
        var title = Widgets.Note("Rychlost");
        title.CustomMinimumSize = new Vector2(TitleWidth + 6f, 0f);
        _board.AddChild(title);
        _board.AddChild(Widgets.Text($"{prefix}Slower", "−", () => Change(() => _boardSpeed = Mathf.Max(LeastBoardSpeed, _boardSpeed - 10))));
        _board.AddChild(_boardText);
        _board.AddChild(Widgets.Text($"{prefix}Faster", "+", () => Change(() => _boardSpeed = Mathf.Min(GreatestBoardSpeed, _boardSpeed + 10))));
        _board.AddChild(_etcs);
        row.AddChild(_board);
        row.AddChild(_none);
        _mounts = Widgets.TextChoice(parent, $"{prefix}Mount", "Umístění", ["Na zemi", "Na troleji"], 0, i => Change(() => IsHung = i == 1),
            ["Vlastní stožár vedle koleje", "Na sloupu nebo bráně troleje. Bez troleje bude stát na zemi"], TitleWidth);
        Refresh();
    }

    public static string NameOf(SignalType type) => Types[(int)type].Name;

    /// <summary>Shows the settings of a signal.</summary>
    public void Show(SignalType type, int speed, bool isHung)
    {
        (Type, IsHung) = (type, isHung);
        if (TrackSignal.IsSpeedBoard(type))
            _boardSpeed = speed;
        else
            _lightSpeed = speed;
        Refresh();
    }

    private void Change(Action change)
    {
        change();
        Refresh();
        Changed?.Invoke();
    }

    private void Refresh()
    {
        _types.Show((int)Type);
        _mounts.Show(IsHung ? 1 : 0);
        _lights.Show(Array.IndexOf(LightSpeeds, _lightSpeed));
        _lights.Root.Visible = TrackSignal.CanShowSpeed(Type);
        _board.Visible = TrackSignal.IsSpeedBoard(Type);
        _none.Visible = !_lights.Root.Visible && !_board.Visible;
        _etcs.Visible = _boardSpeed > Interlocking.MostWithoutEtcs;
        _boardText.Text = $"{_boardSpeed} km/h";
    }
}
