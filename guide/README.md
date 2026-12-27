# YarixAmp guide

Start with the [player manual](../MANUAL.md) or [Visualizer Studio](visualizers.md).
This guide covers macOS builds of YarixAmp. Plug-ins have their own version numbers.
The [developer kit](../plugins/README.md) explains how to build a package.

Network access starts off. Choose **Allow Network Once…** only for a trusted
plug-in that needs it. See [network and file access](../NETWORK.md#app-sandbox-prototype).

## Installing a plug-in

1. Build the `.yarixplugin` package from the [plug-in sources](../plugins/README.md). Existing `.macampplugin` installations keep working. Confirming replacement resets settings and leaves the new copy disabled.
2. Unzip it and double-click the `.yarixplugin` or `.macampplugin` inside (or drop it on YarixAmp). YarixAmp asks before installing.
3. Choose **YarixAmp → Plug-ins…**, select the package and click **Enable**.
   Use **Configure…** to edit its settings. For trusted network tools,
   **Allow Network Once…** grants access for this run. Use **Revoke Network**
   to stop network access.

Use **Remove…** in the same panel to remove a managed copy from the active
profile. The source bundle stays intact. Replacing a package resets its settings
and leaves it disabled.

## Skins

Press **K** to open a local WSZ or high-resolution MSZ. Press **9** to restore
Afterglow. The [skin guide](../MANUAL.md#choose-a-skin) explains how to get Classic.

## Plug-ins

| Plug-in | What it adds | Version |
|---|---|---|
| [FFmpeg](plugins/ffmpeg.md) | VP8, FFV1, MJPEG, WavPack and TTA. Ogg Vorbis and MP3 for CD Ripping and Disk Writer | 1.5 |
| [Modules](plugins/modules.md) | Tracker music: MOD, XM, S3M, IT and more | libopenmpt 0.8.10 |
| [Chiptune](plugins/chiptune.md) | Game console music: NSF, SPC, GBS, VGM and more | Game_Music_Emu 0.6.5 |
| [Lyrics](plugins/lyrics.md) | The playing track's lyrics in a skinned window, synced lines | 1.1 |
| [Sleep Timer](plugins/sleep-timer.md) | Stops, fades out or pauses after a time or at the end of the track; its own small window | 1.3 |
| [Notifications](plugins/notifications.md) | A macOS notification when the track or radio song changes | 1.0 |
| [Discord Now Playing](plugins/discord.md) | "Listening to YarixAmp" with the track on your Discord profile | 1.0 |
| [ReplayGain](plugins/replaygain.md) | Every track at the same loudness, from tags or a measurement | 1.1 |
| [Remote](plugins/remote.md) | See and control YarixAmp from a phone on the same network | 1.2 |
| [Radio Recorder](plugins/radio-recorder.md) | Saves the radio station you listen to, a file for each song; its own recording window | 1.2 |
| [Enhancer](plugins/enhancer.md) | Fidelity, ambience, 3D surround, boost and bass in its own window (DSP/Effect) | 1.1 |
| [SHOUTcast Source](plugins/shoutcast-source.md) | Your own internet radio: what YarixAmp plays, as MP3, to a SHOUTcast or Icecast server (DSP/Effect) | 1.0 |
| [Auto-Tag](plugins/auto-tag.md) | Fixes the playlist files' artist, title, album, year and track number from MusicBrainz | 1.0 |
| [Jellyfin](plugins/jellyfin.md) | Browse and play music, edit server playlists, change favorites and enqueue Instant Mix | 1.0 |
| [Plex](plugins/plex.md) | Browse, search and play the music and playlists of your Plex Media Server | 1.0 |
| [Finder Tags](plugins/finder-tags.md) | Finder's colour tags and your own on playlist files, from the playlist's right-click menu | 1.0 |
| [Listening Stats](plugins/listening-stats.md) | Your Top 10 songs, artists and stations of 3 days, a week or a month, a chart of listening time, covers and play keys; kept on this Mac | 1.0 |
| [Signal Processing Studio](plugins/signal-processing-studio.md) | Seven built-in effects and support for local `.sps` files | 1.0 |

## Built-in features

| Feature | What it adds |
|---|---|
| [AVS presets](plugins/avs-presets.md) | Six original presets and a visual editor |
| [MilkDrop presets](plugins/milkdrop-presets.md) | Load your own local collection |
| [Album Art](plugins/album-art.md) | The playing track's cover in a docked window |
| [Visualizer Studio](visualizers.md) | YarixAmp's own visualizations, MilkDrop, What A Goom! and AVS in one window |
