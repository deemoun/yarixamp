# Auto-Tag (gen_autotag)

**Version 1.0** · General Purpose plug-in · requires tags.review · uses the network ·
[source](../../plugins/gen_autotag/)

Fixes the tags of the files in your playlist from [MusicBrainz](https://musicbrainz.org): artist, title, album, year
and track number. You see what it found before anything is written, and files it isn't sure about stay as they are.
Winamp 2.95 had nothing like it (Auto-Tag came with Winamp 5, on Gracenote), so it is an optional plug-in.

<p align="center"><img src="../images/auto-tag-window.png" width="563" alt="Auto-Tag window: seven playlist files, six with the album MusicBrainz found (A Night at the Opera, Discovery, Nevermind, Thriller, OK Computer, Sweet Dreams), Sweet Dreams unchecked to skip it, one file with no match; Look up, Apply and All on top"></p>

## Turning it on

Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose**. The window opens and closes from
the main menu (right-click the player or ⌥F) ▸ **Auto-Tag**.

## Tagging files

1. Put the files in the playlist. The window lists the MP3, FLAC and M4A files in it.
2. Choose **Allow Network Once** and click **Look up**. Each file is looked up by its artist, title and length, one a second (MusicBrainz asks clients
   to go no faster), so 100 files take about two minutes. **Stop** ends it early. When MusicBrainz is busy a file
   shows "lookup failed": click **Look up** again and it asks only for the files it has no match for yet, keeping
   what it found.
3. Under each file the window shows what it found: `→ Artist - Title · Album (Year) #track`. Click a file to uncheck
   it, or use **All** to check or uncheck them all.
4. Click **Apply** and review up to ten checked files in the desktop confirmation dialog. Repeat for larger sets.

Only these five tags change. Cover art, genre, comments, ReplayGain and other tags stay as they were.

## What it finds and what it skips

- A file without artist and title tags is looked up by its name when the name reads `Artist - Title`
  (`03 - Artist - Title.mp3` works too) or `Title (Artist)`, as YouTube downloads are named
  (`Title (Artist) [video id].mp3`). Otherwise it shows "no artist to search by".
- A song is on many records. Auto-Tag takes the well-known recording of the right length (within 3 seconds) and its
  original studio album, then a single or EP, then a compilation, then a live album.
- No match for the title, artist and length: "no match", and the file is left alone.
- Not listed: other formats (Ogg, Opus, WMA and others), radio streams, Subsonic tracks, and an album image with a
  CUE sheet (one file holds many tracks).

With **Preferences ▸ Setup ▸ No Internet connection available**, Look up does nothing.

## How the files are written

The desktop uses its local tag editor for MP3, FLAC and M4A. It writes a
temporary copy next to each original, verifies audio and tags and replaces
the original only if verification succeeds. Each file is independent.
The plug-in receives no extra filesystem permissions.

## Settings

None.
