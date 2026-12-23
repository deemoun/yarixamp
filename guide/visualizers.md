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

### AVS editor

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

The following sections cover the optional Swift fallback.

## Classic Studio

Besides the spectrum analyzer and oscilloscope in the main window, YarixAmp has the
**Visualizer Studio**: one window with four groups of visualizations. It docks to the player windows like Winamp's AVS
window and opens again where it was left.

<p align="center"><img src="images/studio-goom.jpg" width="820" alt="What A Goom! in the Visualizer Studio, with the track and the keys shown at the bottom"></p>

- **⌃⇧K** opens and closes the Studio.
- **⌥K** opens the settings of the selected visualization plug-in (**Preferences ▸ Plug-ins ▸ Visualization**).

## Keys in the Studio

The same in all four groups:

| Key | Does |
|---|---|
| Space or Tab | The next group: YarixAmp's own → MilkDrop → What A Goom! → AVS |
| , and . | Previous / next preset (the physical keys, so Б / Ю on a Russian layout too) |
| Right-click | The menu: the window's commands, then the presets, then the shown one's settings |
| F or ⌥Return | Full screen |
| Esc | Close |
| C, ← →, ↑ ↓ | Play / pause, previous / next track, volume |

## YarixAmp's own

Fire Spectrum & Peak Glow, Retro Phosphor CRT Oscilloscope, Neon Cyber City Spectrum, Matrix Digital Rain, Solar
Radial Orb, Spectrogram (scrolling) and Waveform. Pick one in the right-click menu or step through with , and .

<img src="images/studio-fire-spectrum.jpg" width="820" alt="Fire Spectrum & Peak Glow: orange spectrum bars with peaks and a floor reflection">

## MilkDrop

<img src="images/studio-milkdrop.jpg" width="820" alt="A MilkDrop preset in the Visualizer Studio">

MilkDrop presets through [projectM](https://github.com/projectM-visualizer/projectm). Presets live in
`~/Library/Application Support/YarixAmp/Milkdrop`; the [Cream of the Crop pack](plugins/milkdrop-presets.md) adds 9,795. The right-click menu lists presets by folder, and
**Find Preset** searches all of them.

<p align="center"><img src="images/milkdrop-menu.jpg" width="600" alt="The MilkDrop right-click menu: Fullscreen, Find Preset and the preset folders, with one folder open"></p>

Use **Open presets folder** for local MilkDrop files.

## What A Goom!

Jean-Christophe Hoelt's What A Goom! 1.99.4. **Right-click ▸ Presets** or F1–F8 selects an effect.

## Advanced Visualization Studio

<img src="images/studio-avs.jpg" width="820" alt="An AVS preset: coloured rays from the centre">

AVS 2.81d, native on Apple Silicon and Intel, with 35 presets; the [Winamp 2.95 pack](plugins/avs-presets.md) adds
112 more.

- Right-click for presets; U / Y or . / , next / previous; R random switching; T shows the preset name.
- F1–F12 and 0–9 load a hotkey preset; with ⌃ they save one.
- Use **Preferences ▸ Plug-ins ▸ Visualization** to open the presets folder or import AVS files.
