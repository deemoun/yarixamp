# YarixAmp guide

How YarixAmp's plug-ins and visualizers work and how to set them up. Each page says which version it describes; a page
changes together with its plug-in.

The [App Sandbox prototype](../NETWORK.md#app-sandbox-prototype) limits file access.
Network features require Internet in Setup and **Allow network when online for this
session** in the enabled plug-in's configuration. Changing access restarts the tool.

For writing your own plug-in, see the [Plug-in Developer Kit](../plugins/README.md).

<p align="center">
  <a href="plugins/remote.md"><img src="images/cover-07-plugin-remote.png" width="49%" alt="Remote: YarixAmp on a phone"></a>
  <a href="plugins/lyrics.md"><img src="images/cover-08-plugin-lyrics.png" width="49%" alt="Lyrics docked to the player"></a>
  <a href="visualizers.md"><img src="images/cover-09-visualizer-studio.png" width="49%" alt="Visualizer Studio: MilkDrop, Goom, AVS and Fire Spectrum"></a>
  <a href="#plug-ins"><img src="images/cover-10-more-plugins.png" width="49%" alt="The Enhancer, Sleep Timer and Radio Recorder windows, and the list of optional plug-ins"></a>
</p>

## Installing a plug-in

1. Build the package from the [plug-in sources](../plugins/README.md).
2. Unzip it and double-click the `.macampplugin` inside (or drop it on YarixAmp). YarixAmp asks before installing.
3. Choose **YarixAmp → Plug-ins…**, select the package and click **Enable**.
   Use **Configure…** to edit its settings. For trusted network tools,
   **Allow Network Once…** grants access for this run. Use **Revoke Network**
   to stop network access.

Use **Remove…** in the same panel to remove a managed copy from the active
profile. The source bundle stays intact. Replacing a package resets its settings
and leaves it disabled.

## HD skins

HD skins (`.msz`) and the YarixAmp HD Skins pack are downloaded from
[macamp-skins](https://github.com/alexrel/macamp-skins#download): open a `.msz` in YarixAmp, or install the pack like a
plug-in.

## Plug-ins

| Plug-in | What it adds | Version | YarixAmp |
|---|---|---|---|
| [FFmpeg](plugins/ffmpeg.md) | MKV, WebM, AVI, WMV, WMA, APE, WavPack, AC-3, DTS and more; Ogg Vorbis and MP3 for CD Ripping and Disk Writer | 1.2 | 0.12 |
| [Modules](plugins/modules.md) | Tracker music: MOD, XM, S3M, IT and more | libopenmpt 0.8.10 | 0.12 |
| [Chiptune](plugins/chiptune.md) | Game console music: NSF, SPC, GBS, VGM and more | Game_Music_Emu 0.6.5 | 0.12 |
| [Lyrics](plugins/lyrics.md) | The playing track's lyrics in a skinned window, synced lines | 1.1 | 0.13 |
| [Sleep Timer](plugins/sleep-timer.md) | Stops, fades out or pauses after a time or at the end of the track; its own small window | 1.3 | 0.13 |
| [Notifications](plugins/notifications.md) | A macOS notification when the track or radio song changes | 1.0 | 0.14 |
| [Discord Now Playing](plugins/discord.md) | "Listening to YarixAmp" with the track on your Discord profile | 1.0 | 0.13 |
| [ReplayGain](plugins/replaygain.md) | Every track at the same loudness, from tags or a measurement | 1.1 | 0.14 |
| [Remote](plugins/remote.md) | See and control YarixAmp from a phone on the same network | 1.2 | 0.15 |
| [Radio Recorder](plugins/radio-recorder.md) | Saves the radio station you listen to, a file for each song; its own recording window | 1.2 | 0.14 |
| [Enhancer](plugins/enhancer.md) | Fidelity, ambience, 3D surround, boost and bass in its own window (DSP/Effect) | 1.1 | 0.16 |
| [SHOUTcast Source](plugins/shoutcast-source.md) | Your own internet radio: what YarixAmp plays, as MP3, to a SHOUTcast or Icecast server (DSP/Effect) | 1.0 | 0.18 |
| [Auto-Tag](plugins/auto-tag.md) | Fixes the playlist files' artist, title, album, year and track number from MusicBrainz | 1.0 | 0.19 |
| [Jellyfin](plugins/jellyfin.md) | Browse and play music, edit server playlists, change favorites and enqueue Instant Mix | 1.0 | 0.20 |
| [Plex](plugins/plex.md) | Browse, search and play the music and playlists of your Plex Media Server | 1.0 | 0.19 |
| [Finder Tags](plugins/finder-tags.md) | Finder's colour tags and your own on playlist files, from the playlist's right-click menu | 1.0 | 0.20 |
| [Listening Stats](plugins/listening-stats.md) | Your Top 10 songs, artists and stations of 3 days, a week or a month, a chart of listening time, covers and play keys; kept on this Mac | 1.0 | 0.19 |
| [Signal Processing Studio](plugins/signal-processing-studio.md) | Winamp's sound-changing presets: vocal remover, echo, stereo width and more, and Winamp's `.sps` files (DSP/Effect) | 1.0 | 0.19 |
| [AVS presets](plugins/avs-presets.md) | The 112 AVS presets Winamp 2.95 installed | pack | 0.10 |
| [MilkDrop presets](plugins/milkdrop-presets.md) | projectM's Cream of the Crop, 9,795 presets | pack | 0.11 |

Built into YarixAmp, no download:

| Plug-in | What it adds |
|---|---|
| [Album Art](plugins/album-art.md) | The playing track's cover in a docked window |
| [Visualizer Studio](visualizers.md) | YarixAmp's own visualizations, MilkDrop, What A Goom! and AVS in one window |
