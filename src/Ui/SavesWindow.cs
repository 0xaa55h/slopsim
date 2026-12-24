using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Saves;

namespace Slopsim.Ui;

/// <summary>Where the player saves the game under a name and goes back to an older one.</summary>
public partial class SavesWindow : GameWindow
{
    private const float ListWidth = 380f;
    private const float ListHeight = 220f;

    public event Action<string>? SaveWanted;
    public event Action<string>? LoadWanted;
    public event Action<string>? DeleteWanted;

    private readonly LineEdit _name = Widgets.Entry("SaveName", "Název", SaveFolder.LongestName);
    private readonly Label _news = Widgets.Note();
    private readonly VBoxContainer _list = Widgets.Spaced(new VBoxContainer { SizeFlagsHorizontal = SizeFlags.ExpandFill }, 1);

    public override void _Ready()
    {
        base._Ready();
        SetTitle("Uložené hry");
        var row = Widgets.Spaced(new HBoxContainer(), 4);
        _name.SizeFlagsHorizontal = SizeFlags.ExpandFill;
        _name.TextSubmitted += _ => Save();
        row.AddChild(_name);
        row.AddChild(Widgets.Text("SaveGame", "Uložit", Save, "Uloží koleje, nádraží, návěstidla i vlaky na cestě. Hra stejného názvu se přepíše"));
        Rows.AddChild(row);

        var scroll = new ScrollContainer { CustomMinimumSize = new Vector2(ListWidth, ListHeight), HorizontalScrollMode = ScrollContainer.ScrollMode.Disabled };
        var beside = new MarginContainer { SizeFlagsHorizontal = SizeFlags.ExpandFill };
        beside.AddThemeConstantOverride("margin_right", 6);
        beside.AddChild(_list);
        scroll.AddChild(beside);
        var well = new PanelContainer { ThemeTypeVariation = "Well" };
        well.AddChild(scroll);
        Rows.AddChild(well);
        _news.AutowrapMode = TextServer.AutowrapMode.WordSmart;
        Rows.AddChild(_news);
    }

    private void Save()
    {
        _name.ReleaseFocus();
        if (SaveFolder.Clean(_name.Text) is var name && name != "")
            SaveWanted?.Invoke(name);
        else
            Tell("Napiš, jak se má uložená hra jmenovat", false);
    }

    /// <param name="name">What to offer for the next save.</param>
    public void Open(IReadOnlyList<(string Name, DateTime Saved)> games, string name)
    {
        _name.Text = name;
        _news.Text = "";
        List(games);
        Appear();
    }

    public void Close() => Visible = false;

    /// <summary>Says how it went.</summary>
    public void Tell(string news, bool isGood)
    {
        _news.Text = news;
        _news.SelfModulate = isGood ? GameTheme.Going : GameTheme.Waiting;
    }

    public void List(IReadOnlyList<(string Name, DateTime Saved)> games)
    {
        foreach (var child in _list.GetChildren())
        {
            _list.RemoveChild(child);
            child.QueueFree();
        }
        foreach (var (game, i) in games.Select((g, i) => (g, i)))
        {
            var row = Widgets.Spaced(new HBoxContainer(), 4);
            var name = new Label { Text = game.Name, SizeFlagsHorizontal = SizeFlags.ExpandFill, ClipText = true, TextOverrunBehavior = TextServer.OverrunBehavior.TrimEllipsis };
            row.AddChild(name);
            row.AddChild(Widgets.Note(game.Saved.ToString("d. M. yyyy H:mm")));
            row.AddChild(Widgets.Text($"Load{i}", "Načíst", () => LoadWanted?.Invoke(game.Name), "Současná hra se zahodí, pokud není uložená"));
            Button delete = null!;
            bool isSure = false;
            // Gone for good, so it takes two clicks.
            delete = Widgets.Text($"Delete{i}", "Smazat", () =>
            {
                if (isSure)
                    DeleteWanted?.Invoke(game.Name);
                (isSure, delete.Text) = (true, "Opravdu?");
            });
            delete.CustomMinimumSize = new Vector2(66, Widgets.RowHeight);
            row.AddChild(delete);
            _list.AddChild(row);
        }
        if (games.Count == 0)
            _list.AddChild(Widgets.Note("Zatím nic uloženého."));
    }
}
