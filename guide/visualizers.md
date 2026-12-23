# Visualizers

## macOS desktop

Open **Visualizers** and choose **AVS** (⌥⌘4), **MilkDrop** (⌘6) or
**GOOM** (⌘7). In Studio, press **1/2/3** to change engines, **←/→**
to change presets, **Space** to toggle rotation, **F** for full screen
or **Esc** to close. Use **Dock / Undock Studio** to attach it to the player.

**Visualizer Settings** (K) controls rotation, shuffle, AVS dissolves,
Retina rendering and GOOM resolution, CinemaScope and frame limit.
Zero removes the GOOM limiter. Playback updates still determine the
maximum refresh rate. Studio stores settings, selections and favorites
in the desktop profile's `studio.json`. Automatic rotation pauses during
editing, when playback is paused or when the window is hidden.

**Select Preset** (L) accepts part of a name. **Toggle Favorite** moves
a preset to the starred section. **Import Presets** copies individual
local files without replacing existing files. For a whole pack, use
**Open Presets Folder**, copy the pack and reopen the engine. Install
only trusted presets. They run inside the player.

### MilkDrop

Use [local MilkDrop presets](plugins/milkdrop-presets.md) with their textures.
The engine runs locally and does not fetch a collection.

### AVS editor

Start with one of the [six bundled presets](plugins/avs-presets.md).

Press **E**. Select a component in the indented tree and choose an effect
to add. New effects go inside lists or after the selected effect. Choose
a destination and use **Before** or **Inside** to move the selection.
You can also duplicate, disable or delete it.

Choose a parameter, edit its value and press **Apply**. Colors use
`#RRGGBB`. Expressions accept multiple lines. List parameters offer
**Append** and **Remove last**. **Save As** writes a legacy `.avs`
file. Save before quitting. Presets using FunkyFX FyrewurX v1 retain
their enabled flag and color, with an approximate fireworks animation.

Use **F1–F12** or the number row for hotkey presets. **Control** saves
the current preset to a slot. To recall number slots 1–3, hold **Option**
because the plain keys change engines. **Shift** selects a second bank
of digit slots. **U/Y** step forward/back and **R** toggles rotation.

### GOOM

Use **F1–F8** for effects, **M** to toggle the textured cube and
**+ / −** to move its camera. The Visualizers menu includes 1×, 2×
and 4× window zoom. The cube uses a 256 × 256 GOOM texture.
