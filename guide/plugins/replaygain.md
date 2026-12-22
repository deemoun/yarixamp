# ReplayGain (gen_replaygain)

**Version 1.1** · General Purpose plug-in · needs YarixAmp 0.14 · no network ·
[source](../../plugins/gen_replaygain/)

Plays every track at the same loudness, so a quiet 70s record and a loud modern master sit together without touching
the volume. Your files are never changed.

## Turning it on

Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose**. The level is set before a track
starts, crossfades included. Turning the plug-in off brings every track back to its own level.

## Where the level comes from

1. **ReplayGain tags** in the file (written by foobar2000, MusicBrainz Picard, `loudgain` and others).
2. **A measurement** for a file without tags: loudness by EBU R128 / ITU-R BS.1770 against −18 LUFS, the ReplayGain
   2.0 reference. 5.1 files count the surround channels as the standard says.
   - The first time, a quick estimate (about 0.1 s) starts the track; the full measurement (0.5–1 s) runs in the
     background and is remembered, so next time the exact level is ready at once.
   - While a track plays, the next ones in the playlist and the rest of its folder are measured ahead.

A quiet track is raised, but never past its peak: no clipping. The quick estimate only ever lowers.

## Settings

<img src="../images/replaygain-configure.png" width="400" alt="ReplayGain Configure window: mode and files without tags">

| Setting | Choices | What it does |
|---|---|---|
| Mode | Track / Album | Track: every song at the same loudness. Album: one level per album, so quiet and loud songs keep their difference. |
| Files without tags | Measure loudness / Play as recorded | Measure, or leave untagged files as they are. |

A change applies to the playing track at once. In Album mode, files without tags form an album when they share a
folder and an album name.
