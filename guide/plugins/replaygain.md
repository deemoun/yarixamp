# ReplayGain (gen_replaygain)

**Version 1.1** · General Purpose plug-in · needs YarixAmp 0.14 · no network ·
[source](../../plugins/gen_replaygain/)

Plays every track at the same loudness, so a quiet 70s record and a loud modern master sit together without touching
the volume. Your files are never changed.

## Turning it on

Open **YarixAmp → Plug-ins…**, install ReplayGain and click **Enable**. The player waits up to 300 ms for gain at load. Preloaded tracks never wait. Turning the plug-in off brings every track back to its own level.

## Where the level comes from

1. **ReplayGain tags** in the file (written by foobar2000, MusicBrainz Picard, `loudgain` and others).
2. **A measurement** for a file without tags: loudness by EBU R128 / ITU-R BS.1770 against −18 LUFS, the ReplayGain
   2.0 reference. 5.1 files count the surround channels as the standard says.
   Playback starts at the recorded level while an untagged track is measured.
   The result applies during playback and is cached in memory for this run.
   Album mode groups files by folder and album title in the supplied playlist.
   Files outside the helper's readable locations may play at their recorded level.

Positive adjustments are capped at the measured peak or the matching peak
tag. A tag without a peak never boosts the signal.

## Settings

<img src="../images/replaygain-configure.png" width="400" alt="ReplayGain Configure window: mode and files without tags">

| Setting | Choices | What it does |
|---|---|---|
| Mode | Track / Album | Track: every song at the same loudness. Album: one level per album, so quiet and loud songs keep their difference. |
| Files without tags | Measure loudness / Play as recorded | Measure, or leave untagged files as they are. |

A change applies to the playing track at once. In Album mode, files without tags form an album when they share a
folder and an album name.
