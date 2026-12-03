---
status: accepted (built)
---

# User presets are JSON files in a per-user folder, handled by a module every plugin copies

Users can save the current settings as a preset of their own, load it later from the same menu as the factory presets ([ADR 0012](0012-factory-presets-in-the-editor.md)), and delete it. All of it is in `src/user_presets.rs`, which has nothing specific to Open Ring Modulator: the plugin passes in its name, its CLAP ID, the parameters a preset leaves alone (`presets::KEPT`) and its factory presets. Every Hamelatoire plugin copies that file unchanged, since the plugins share no crate. The copy here is the same as in [Open Lo-fi](https://github.com/hamelatoire-plugins/open-lofi), which made the decision in its ADR 0016.

## Where the files go

One file per preset, `<name>.json`, in:

| System  | Folder                                                    |
| ------- | --------------------------------------------------------- |
| Windows | `Documents\Hamelatoire\Open Ring Modulator\Presets`       |
| Linux   | `~/Documents/Hamelatoire/Open Ring Modulator/Presets` (the XDG documents folder, else `~/.local/share`) |
| macOS   | `~/Library/Audio/Presets/Hamelatoire/Open Ring Modulator/Presets` |

The plugin name is `Plugin::NAME` ("Open Ring Modulator"). Documents is where people look for their own files and what they back up, and it's the same folder for every host, format (VST3, CLAP, AU) and plugin version. On macOS, writing to Documents makes the system ask the host for permission, and `~/Library/Audio/Presets` is Apple's place for audio presets, which hosts and users already know. The editor's Folder button opens the folder in the file manager, so nobody has to find it by hand. Plain files can be copied, shared, synced and put under version control; a preset is shared by sending the file.

## The file

```json
{
  "format": 1,
  "plugin": "com.hamelatoire.ring-modulator",
  "name": "My Ring",
  "values": { "mode": 0.0, "frequency": 440.0, "waveform": 2.0, "feedback": 0.2 }
}
```

- `values` has every parameter, by its `#[id]`, as a **plain** value: the units the knob shows, switches as 0 or 1, choices by their index. The factory presets use the same form. Plain values stay meaningful if a parameter's range or skew changes, they're readable and editable by hand, and they are what a user would compare. Normalized values would silently change meaning with the range.
- The file name is the preset's name in the menu, so renaming a file renames the preset. `name` only brings back characters a file name can't hold ("A/B" is stored as `A_B.json`).
- `plugin` is the CLAP ID, so a file dropped in the wrong plugin's folder is skipped.

## Compatibility

- **Unknown IDs are ignored** (a newer version's parameters, or a removed one). **Missing IDs go back to their default** (an older file without a newer parameter), like a factory preset that leaves a parameter out, so loading a preset always gives the same sound.
- Unknown fields are ignored, so adding fields needs no new format. `format` goes up only for a change older versions can't read, and they skip such files.
- A file that isn't valid JSON, has a value of the wrong type, has a newer `format` or another plugin's ID is skipped; the menu counts the skipped files. Nothing panics on a bad file.
- Parameter IDs were already permanent for saved sessions; presets are one more reason.

## Behaviour

- Loading goes through the host (`GuiContext`), one gesture per parameter, like a factory preset, so it's undoable and automatable. The `KEPT` globals (mix and output) are saved in the file but left where they are on loading, the same rule as the factory presets, so presets can be auditioned at the user's level and blend.
- The menu shows the selected user preset's name while every parameter matches it, then the factory preset that matches, then "Custom".
- The selected user preset's name is a `#[persist]` field (`user-preset`), so it survives closing the editor and reloading the project. It's only written from the GUI thread and by the host's state loading, never read by `process`.
- The menu is in the top bar in both the simple and the advanced view ([ADR 0014](0014-simple-and-advanced-views.md)); the advanced view flag is not a parameter and isn't saved in preset files.
- Save asks for a name, prefilled with the selected preset's, and asks before replacing an existing file. The file is written to a temporary file and renamed, so a failed write never leaves half a preset. Delete asks first and removes the file.
- Names are made safe for every system's file names: `<>:"/\|?*` and control characters become `_`, no leading dot or trailing dot or space, Windows' device names (`CON`, `NUL`, `COM1`…) get a leading `_`, and at most 64 characters.
- All file access is on the GUI thread, when the editor opens, when the menu opens, and on Save, Delete and Folder. The audio thread never touches it.

## Considered Options

- **The host's own preset system:** it differs per host and format, doesn't move between hosts, and CLAP needs a preset-discovery factory nice-plug doesn't provide (ADR 0012).
- **Normalized values:** what the host and `GuiContext` use, but a range change would silently turn every saved preset into a different sound.
- **One file with every preset:** harder to share one preset, and one bad write loses them all.
- **A shared crate:** the plugins are separate repositories with no shared crate; a copied file with its tests keeps each repository building on its own.
- **`~/Library/Application Support` or a config folder everywhere:** hidden from most users, and on Windows and Linux not where people look for their files.

## Consequences

- Keyboard input in the name prompt depends on the host passing keys to the plugin window, like any text field in the editor.
- Changing `Plugin::NAME` moves the presets folder; don't, or move the files.
- A fix to `user_presets.rs` has to be copied to every plugin.
