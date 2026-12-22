# Enhancer (dsp_enhancer)

**Version 1.1** · DSP/Effect plug-in · needs YarixAmp 0.16 · no network ·
[source](../../plugins/dsp_enhancer/)

Makes the music fuller, in the spirit of the sound enhancers of Winamp's day: brighter highs, a touch of room, a
wider stereo picture, more punch and deeper bass, with its own window you keep next to the player and turn while the
music plays.

## Turning it on

Install the plug-in and pick **YarixAmp Enhancer** in **Preferences ▸ Plug-ins ▸ DSP/Effect**. As in Winamp, one
DSP/Effect plug-in works at a time: picking Enhancer turns YarixAmp's own DSP Effects (pitch, tempo, reverb) off, and
**(none)** turns both off. **Configure** opens Enhancer's window; it sticks to the player's windows like the
equalizer, follows Double Size and opens again next time if you leave it open.

## The window

<img src="../images/enhancer-window.png" width="550" alt="Enhancer window: Fidelity, Ambience, 3D Surround, Dynamic Boost and Hyperbass sliders, Power, Speakers and Headphones">

| Control | What it does | Starts at |
|---|---|---|
| Fidelity | Brings back the highs above 3 kHz with a little sparkle, as compressed music loses them | 30 |
| Ambience | A small room around the sound | 0 |
| 3D Surround | Widens the stereo picture, up to twice as wide | 30 |
| Dynamic Boost | Louder, with the loud parts held back so they don't grow with it | 20 |
| Hyperbass | Raises the low end under about 150 Hz, so it is heard on laptop speakers too | 40 |
| Speakers / Headphones | Headphones mixes a little of each channel into the other ear, the way speakers reach both ears; it takes the "inside your head" edge off old stereo recordings | Speakers |
| Power | Off: the sound passes exactly as it was, for comparing | On |

Drag a slider, click its track to jump there, or turn the mouse wheel over it. Peaks are rounded off softly instead
of clipping, whatever the settings. From YarixAmp 0.17 (plug-in 1.1) its title bar dims while another window is in front, as the player's do, and it stays sharp at Double Size.

## Good to know

- The sound comes out of the plug-in a tenth of a second later. You won't notice it while listening; the time
  display and the visualization show what you hear.
- If the plug-in can't keep up or stops, the music plays on unchanged; it never stops the sound.
- It works on everything YarixAmp plays: files, CDs, radio, media servers.
