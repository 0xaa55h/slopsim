using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace Slopsim.Saves;

/// <summary>Saved games in a folder, one file each, named by the player.</summary>
public sealed class SaveFolder(string folder)
{
    public const int LongestName = 40;
    private const string Ending = ".json";

    /// <summary>What there is, the newest first.</summary>
    public IReadOnlyList<(string Name, DateTime Saved)> List() => !Directory.Exists(folder) ? []
        : Directory.GetFiles(folder, $"*{Ending}").Select(f => (Path.GetFileNameWithoutExtension(f), File.GetLastWriteTime(f))).OrderByDescending(f => f.Item2).ToList();

    public bool Has(string name) => File.Exists(FileOf(name));

    /// <summary>The name as it can be used for a file on any system. Empty if nothing is left of it.</summary>
    public static string Clean(string name)
    {
        var kept = new string(name.Where(c => !char.IsControl(c) && !"<>:\"/\\|?*".Contains(c)).ToArray()).Trim().Trim('.').Trim();
        return kept.Length > LongestName ? kept[..LongestName].Trim() : kept;
    }

    /// <summary>Replaces an older one of the same name, which stays as it was if anything goes wrong.</summary>
    public void Write(string name, string text)
    {
        Directory.CreateDirectory(folder);
        string file = FileOf(name), draft = file + ".tmp";
        File.WriteAllText(draft, text);
        File.Move(draft, file, true);
    }

    public string Read(string name) => File.ReadAllText(FileOf(name));

    public void Delete(string name) => File.Delete(FileOf(name));

    private string FileOf(string name) => Path.Combine(folder, Clean(name) + Ending);
}
