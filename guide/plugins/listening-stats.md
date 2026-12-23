# Listening Stats (gen_stats)

**Version 1.0** · General Purpose plug-in · needs YarixAmp 0.19 · no network ·
[source](../../plugins/gen_stats/)

Counts what you play and shows it in a window of its own: your Top 10 songs, artists or radio stations of the last
3 days, week or month, a chart of how much you listened, each song's cover and a key to play it again. Everything
stays on this Mac; nothing is sent anywhere.

## Turning it on

Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose ▸ Configure** (**Enable YarixAmp
Listening Stats**). From then on every play is counted, with the window open or not. Open the window from the main
menu, with the other plug-in windows.

## The window

<img src="../images/stats-window.png" width="550" alt="Listening Stats window: Tracks and Week keys lit, a chart of listening time per day, the Top 10 songs with covers, level bars, play counts and play keys, the week's total at the bottom">

| Part | What it does |
|---|---|
| TRACKS / ARTISTS / STATIONS | What the list ranks: songs and artists by plays, stations by time listened |
| 3 DAYS / WEEK / MONTH | The period. The chart shows listening time per 6 hours over 3 days, per day over a week or a month; today is on the right. Hover a column for its day, plays and time |
| The list | The first with its cover big, then 2 to 10, each with a bar against the first. A song heard on the radio says on which station |
| ▶ | Plays an available playlist entry. Add removed files to the playlist before replaying them. Radio entries use session identifiers and receive no private stream URL |
| MISSING | The file or station is unavailable to the plug-in |
| The bottom line | The period's total time and plays |

## What counts

- A play counts once you've heard half the song or 4 minutes of it, as Last.fm counts; a radio song after 30 seconds.
  Shorter listens still add their time. Paused time isn't counted.
- A station that doesn't name its songs adds time to the station, not plays.
- The same song from two files (same artist and title) is one song.
- Covers come from the file's tags or a `cover.jpg` / `folder.jpg` next to it, kept as small thumbnails.

## Where it's kept

`~/Library/Application Support/YarixAmp/Plugins/com.yarixamp.plugin.stats/stats.sqlite`, relative to the helper home directory. This is a SQLite file you can open with
any SQLite tool. **Clear cache** in Preferences doesn't touch it. To start over, press **Reset statistics...** in the
plug-in's Configure and confirm: every play, song and cover is deleted, and what plays now counts from that moment.
