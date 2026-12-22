# Signal Processing Studio (dsp_sps)

**Version 1.0** · DSP/Effect plug-in · needs YarixAmp 0.19 · no network ·
[source](../../plugins/dsp_sps/)

Winamp's Signal Processing Studio: each preset is a small program that changes the sound, with four sliders and four
trigger keys to play it with. It comes with seven presets of its own and loads the `.sps` presets made for Winamp.

## Turning it on

Install the plug-in and pick **YarixAmp Signal Processing Studio** in **Preferences ▸ Plug-ins ▸ DSP/Effect**. As in
Winamp, one DSP/Effect plug-in works at a time: picking it turns YarixAmp's own DSP Effects (pitch, tempo, reverb) off.
**Configure** opens its window; it docks to the player's windows like the equalizer, follows Double Size and opens
again next time if you leave it open.

## The window

<img src="../images/sps-window.png" width="550" alt="Signal Processing Studio window: the Echo preset with Delay, Repeats, Level and Ping-pong sliders, Enable, Prev, Next, Triggers 1 to 4 and Presets">

| Control | What it does |
|---|---|
| Preset name | The preset playing now. "(error)" after it: part of its program didn't work, the player's song title says what |
| Sliders | What each one does is written under it, with its top and bottom ends above and below. Only the sliders the preset uses are shown, side by side in the middle |
| ENABLE | Off: the sound passes exactly as it was, for comparing |
| PREV / NEXT | The previous or next preset; the sliders move to where that preset starts |
| TRIGGERS 1–4 | Keys a preset can react to, such as Stutter's; the ones the preset doesn't use are dimmed and can't be pressed |
| PRESETS | Opens the list of presets: click one to switch to it. **Open Folder** under the list opens the presets folder in Finder (it is made the first time) |

Drag a slider, click its track to jump there, or turn the mouse wheel over it. The preset and its sliders stay as you
left them next time (**Preferences ▸ Setup ▸ Clear cache** brings back the first preset).

## Presets

| Preset | Sliders | |
|---|---|---|
| Stereo Width | Width, Mono bass | Starts with the sound unchanged; down: towards mono, up: up to twice as wide. Mono bass keeps the low end in the middle, up to 300 Hz |
| Vocal Remover | Remove, Keep bass | Takes out what is in the middle of the mix, usually the voice, keeping the bass and drums under the set frequency |
| Echo | Delay, Repeats, Level, Ping-pong | 20 ms to 1 s; Ping-pong sends the repeats from side to side. Trigger 1 freezes the repeats so they go on without fading (press again to let them fade), Trigger 2 clears them |
| Tremolo & Auto-Pan | Speed, Depth, Mode, Shape | Mode at the bottom: the volume pulses; at the top: the sound swings between left and right. Shape goes from a smooth wave to a hard on / off. Trigger 1 starts the wave again at full volume, to put it on the beat |
| Overdrive | Drive, Tone, Level, Mix | A warm tube-like distortion; Mix blends it with the clean sound |
| Lo-Fi | Bits, Rate, Mix | Fewer bits and a lower sample rate, as old samplers and game consoles sounded |
| Stutter | Length, Mix | Trigger 1 repeats the last moment over and over, Trigger 2 lets the music play on, Trigger 3 makes the loop half as long (press again for shorter), Trigger 4 plays it backwards |

Winamp's own `.sps` files work too: put them in **~/Music/YarixAmp SPS** (Open Folder in the list opens it); they come
after the built-in ones, by file name, the next time the list opens or PREV / NEXT is pressed. A preset is just a text file of code, so you can share it as Winamp users did.

## Good to know

- The programs are in the expression language of Winamp's Signal Processing Studio and AVS. A line it can't read is
  skipped, as it was in Winamp.
- Mono and stereo sound only; with more channels the sound passes unchanged.
- Presets that change the tempo (Winamp's `skip` and `repeat`) play at the normal speed here.
- The sound comes out of the plug-in a tenth of a second later. If a preset is too slow or the plug-in stops, the
  music plays on unchanged; it never stops the sound.
- It works on everything YarixAmp plays: files, CDs, radio, media servers.
