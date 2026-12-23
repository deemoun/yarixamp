# Visualizers

For the default macOS player see [Rust Studio controls](../README.md#visualizers-on-macos). The following guide covers the Swift fallback.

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

Settings (**Preferences ▸ Plug-ins ▸ Visualization ▸ Milkdrop**): **Next preset after** (seconds), **Random order**,
**Sharp Retina rendering** (slower), **Open presets folder** for your own `.milk` files, **Get presets**.

## What A Goom!

Jean-Christophe Hoelt's What A Goom! 1.99.4. **Right-click ▸ Presets** or F1–F8 picks an effect, M toggles the cube,
keypad + / − moves the camera; the right-click menu also has Zoom.

Settings: **Width** (240–800 px) and **Height** (160–600 px) of the picture it draws before scaling, **CinemaScope**,
**Frame rate limit** (5–30 FPS or none).

## Advanced Visualization Studio

<img src="images/studio-avs.jpg" width="820" alt="An AVS preset: coloured rays from the centre">

AVS 2.81d, native on Apple Silicon and Intel, with 35 presets; the [Winamp 2.95 pack](plugins/avs-presets.md) adds
112 more.

- Right-click for presets; U / Y or . / , next / previous; R random switching; T shows the preset name.
- F1–F12 and 0–9 load a hotkey preset; with ⌃ they save one.
- **AVS Editor…** (in Preferences or the right-click menu) edits presets the way Winamp's editor did.

<img src="images/avs-menu.png" width="147" alt="The AVS right-click menu: Fullscreen, AVS Editor and the preset folders">

Settings (**Preferences ▸ Plug-ins ▸ Visualization ▸ Advanced Visualization Studio**): **Randomly switch presets
every** N seconds (with a dissolve), **Presets folder**, **Import presets…** (copies `.avs` files or whole folders,
such as Winamp's `Plugins\avs`), **Get presets**.
