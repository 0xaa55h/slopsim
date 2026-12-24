using System;
using System.IO;
using Godot;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Saves;

/// <summary>Saves the game and loads it again for the player. Ctrl+S saves it under the name used last.</summary>
public partial class SaveView : Node
{
    [Export] public Terrain Terrain { get; set; } = null!;
    [Export] public FleetView Trains { get; set; } = null!;
    [Export] public TrackPanel Panel { get; set; } = null!;
    [Export] public TrackTool Tool { get; set; } = null!;
    [Export] public CameraRig Rig { get; set; } = null!;

    /// <summary>Where the files are. Tests use another place, to leave the player's games alone.</summary>
    [Export] public string Folder { get; set; } = "user://saves";

    private SaveFolder Files => new(ProjectSettings.GlobalizePath(Folder));

    // The name used last.
    private string _name = "";

    public override void _Ready()
    {
        Panel.SavesPicked += Toggle;
        Panel.Saves.Closed += Panel.CloseSaves;
        Panel.Saves.SaveWanted += Save;
        Panel.Saves.LoadWanted += Load;
        Panel.Saves.DeleteWanted += name =>
        {
            if (Try(() => Files.Delete(name), "Smazat se nepovedlo"))
                Panel.Saves.Tell($"„{name}“ je smazaná", true);
            // Not while a button that will be replaced is still handling its click.
            Callable.From(() => Panel.Saves.List(Files.List())).CallDeferred();
        };
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (@event is not InputEventKey { Pressed: true, Keycode: Key.S, CtrlPressed: true } key || key.IsEcho() || !Panel.Visible)
            return;
        if (_name == "")
            Toggle();
        else
            Save(_name);
    }

    private void Toggle()
    {
        if (Panel.Saves.Visible)
            Panel.CloseSaves();
        else
            Panel.OpenSaves(Files.List(), _name != "" ? _name : FreeName());
    }

    private string FreeName()
    {
        for (int i = 1;; i++)
            if (!Files.Has($"Hra {i}"))
                return $"Hra {i}";
    }

    private void Save(string name)
    {
        var view = new SavedView(new Vector2(Rig.TargetFocus.X, Rig.TargetFocus.Z), Rig.TargetSize);
        if (!Try(() => Files.Write(name, SavedGame.Of(Terrain.Seed, view, Trains.Fleet).Write()), "Uložit se nepovedlo"))
            return;
        _name = name;
        Panel.Announce($"Hra je uložená jako „{name}“.");
        if (Panel.Saves.Visible)
        {
            Panel.Saves.List(Files.List());
            Panel.Saves.Tell($"Uloženo jako „{name}“", true);
        }
    }

    private void Load(string name)
    {
        SavedGame? game = null;
        // Read whole first: a broken file must not cost the player the game being played.
        if (!Try(() =>
            {
                game = SavedGame.Read(Files.Read(name));
                if (game.Seed != Terrain.Seed)
                    throw new InvalidDataException("Hra patří k jiné mapě");
            }, "Načíst se nepovedlo"))
            return;
        Tool.Reset();
        game!.Play(Trains.Fleet);
        if (game.View is { } view)
            Rig.JumpTo(TrackMesher.ToWorld(view.Focus), view.Size);
        _name = name;
        Panel.CloseSaves();
        Panel.Announce($"Načtená hra „{name}“.");
    }

    private bool Try(Action action, string failure)
    {
        try
        {
            action();
            return true;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or InvalidDataException)
        {
            // The game's own reasons are for the player; those of the system go to the log.
            if (e is not InvalidDataException)
                GD.PushWarning(e.Message);
            string news = e is InvalidDataException ? $"{failure}: {char.ToLower(e.Message[0])}{e.Message[1..]}" : failure;
            Panel.Announce(news);
            if (Panel.Saves.Visible)
                Panel.Saves.Tell(news, false);
            return false;
        }
    }
}
