# Lyrics (gen_lyrics)

**Version 1.1** · General Purpose plug-in · needs YarixAmp 0.13 · uses the network ·
[source](../../plugins/gen_lyrics/)

The playing track's lyrics in a window drawn with the current skin (GEN.BMP), docked to the player like the playlist.
Synced lyrics follow the song with the current line highlighted; a click on a line jumps there.

<p align="center"><img src="../images/lyrics-window.png" width="826" alt="The Lyrics window docked to the right of the main window, equalizer and playlist, the current line highlighted"></p>

## Turning it on

Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose**. The window opens and closes from
the main menu (right-click the player or ⌥F) ▸ **Lyrics**.

## Where the lyrics come from

In this order, the first one found wins:

1. Lyrics stored in the file's tags.
2. A `.lrc` file next to the track with the same name (`Song.mp3` → `Song.lrc`).
3. [LRCLIB](https://lrclib.net), by artist, title and length. Answers are cached, so a song is looked up once.

If nothing is found, the window says so. With **Preferences ▸ Setup ▸ No Internet connection available**, only tags
and `.lrc` files are used.

## Settings

<img src="../images/lyrics-configure.png" width="400" alt="Lyrics Configure window: font, size and alignment">

| Setting | Choices | Default |
|---|---|---|
| Font | Skin font, Monaco, Menlo, Geneva, SF Pro Display, Courier New, Helvetica | Skin font |
| Size | 7–24 | 10 |
| Align | Left / Center / Right | Left |
