# Lyrics (gen_lyrics)

**Version 1.1** · General Purpose plug-in · needs YarixAmp 0.13 · uses the network ·
[source](../../plugins/gen_lyrics/)

Open **YarixAmp → Plug-ins…**, install Lyrics and click **Enable**.
A native window follows the current line. Click a timed line to seek.
Choose **Show** to reopen the window after closing it.

## Where the lyrics come from

In this order, the first one found wins:

1. Lyrics stored in the file's tags.
2. A `.lrc` file next to the track with the same name (`Song.mp3` → `Song.lrc`).
3. After **Allow Network Once…**, [LRCLIB](https://lrclib.net) can receive
   the artist, title and duration when a local lookup misses.

Local lookup needs file access in the helper. Try tracks in Music.
Streams skip lyrics lookup. A missing result displays “No lyrics found”.

## Settings

<img src="../images/lyrics-configure.png" width="400" alt="Lyrics Configure window: font, size and alignment">

| Setting | Choices | Default |
|---|---|---|
| Font | Skin font, Monaco, Menlo, Geneva, SF Pro Display, Courier New, Helvetica | Skin font |
| Size | 7–24 | 10 |
| Align | Left / Center / Right | Left |
