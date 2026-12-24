using System;
using System.Linq;
using Godot;
using Slopsim.Signals;

namespace Slopsim.Ui;

/// <summary>Type and speed of a signal: of the next one to place, or of one that stands already.</summary>
public sealed class SignalSettings
{
    // In the order of the enum. Tooltips do not wrap, so lines are kept short.
    private static readonly (string Icon, string Name, string Use)[] Types =
    [
        ("signal_entry", "Vjezdové návěstidlo",
            "Povoluje vjezd z trati do stanice.\nStojí na trati před první výhybkou stanice.\nRozsvítí ho postavená cesta."),
        ("signal_exit", "Odjezdové návěstidlo",
            "Povoluje odjezd ze stanice na trať.\nStojí na konci staniční koleje, před výhybkami.\nRozsvítí ho postavená cesta."),
        ("signal_route", "Cestové návěstidlo",
            "Povoluje jízdu z jedné části stanice do další.\nStojí uvnitř větší stanice, mezi vjezdovým a odjezdovým.\nRozsvítí ho postavená cesta."),
        ("signal_block", "Oddílové návěstidlo",
            "Dělí trať mezi stanicemi, aby za sebou mohlo jet víc vlaků.\nPřepíná se samo podle toho, jestli je úsek za ním volný.\nV jeho úseku nesmí být výhybka."),
        ("signal_distant", "Předvěst",
            "Předem ukazuje, co vlak čeká na dalším hlavním návěstidle.\nStojí před ním na zábrzdnou vzdálenost.\nSama vlak nezastaví."),
        ("signal_repeater", "Opakovací předvěst",
            "Opakuje předvěst tam, kde na hlavní návěstidlo není dobře vidět.\nStojí mezi předvěstí a hlavním návěstidlem."),
        ("signal_shunting", "Seřaďovací návěstidlo",
            "Povoluje posun, třeba na odstavnou kolej nebo k vagonům.\nCesta, která u něj začíná nebo končí, smí vést i na obsazenou kolej."),
        ("etcs_stop", "Stop značka ETCS",
            "Místo, kde má zastavit vlak vedený systémem ETCS.\nVe stanici nahrazuje světelné návěstidlo.\nJízdu povoluje postavená cesta."),
        ("etcs_block", "Oddílová stop značka ETCS",
            "Dělí trať s ETCS, aby za sebou mohlo jet víc vlaků.\nNahrazuje oddílové návěstidlo a řídí se sama."),
        ("etcs_location", "Lokalizační značka ETCS",
            "Označuje místo na trati s ETCS pro orientaci strojvedoucího.\nVlaky nezastavuje."),
        ("speed_board", "Rychlostník",
            "Nejvyšší rychlost trati odtud až k dalšímu rychlostníku."),
        ("speed_warning", "Předvěstník",
            "Předem ohlašuje nižší rychlost na dalším rychlostníku.\nStojí před ním na zábrzdnou vzdálenost."),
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
        _types = Widgets.IconChoice(parent, $"{prefix}Signal", Types.Select(t => (t.Icon, $"{t.Name}\n{t.Use}")), columns, 34, i => Change(() => Type = (SignalType)i));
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
