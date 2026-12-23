# Radio Recorder (gen_record)

**Version 1.2** · General Purpose plug-in · requires radio.record · uses the network ·
[source](../../plugins/gen_record/)

Saves the internet radio station YarixAmp plays to files, a file for each song, as Streamripper did for Winamp.

## Turning it on

Enable the plug-in in **Plug-ins** and choose **Allow Network Once**.
With **Record** enabled, the plug-in opens a second connection to the
playing station. The desktop only shares direct public station addresses
without credentials, query strings or fragments. Local files and private
media servers are excluded. Use a folder writable by the helper.

## The window

<img src="../images/radio-recorder-window.png" width="550" alt="Radio Recorder window: the song being recorded, the time and size, REC and SPLIT SONGS">

A small recording deck of its own (YarixAmp 0.16 and later), opened from the main menu with the other plug-in windows
once the plug-in is on. The display shows the song being recorded and, under it, the time and size of its file; when
nothing is being recorded it says why (STANDBY, READY: PLAY A RADIO STATION, a station that can't be saved).
**REC** starts and stops recording without turning the plug-in off; **SPLIT SONGS** is "A file for each song". It
applies from the next song: the file being written isn't cut when you click it. From YarixAmp 0.17 (plug-in 1.2) its title bar dims while another window is in front, as the player's do, and it stays sharp at Double Size.

## Settings

| Setting | What it does |
|---|---|
| Record the radio station playing | REC in the window. Off: the plug-in stays on and records nothing. On by default |
| Save to folder | Where the recordings go, in a folder per station. `~/Music/YarixAmp Radio` by default |
| A file for each song | Starts a new file, named `Artist - Title`, whenever the station reports the next song. Off: one file per listening session, named after the station and the time |

## How it behaves

- It opens its own connection to the station and saves the stream as it comes (MP3, AAC, Ogg, Opus or FLAC), without
  converting it. The station counts it as a second listener.
- Songs split at the exact point where the station's stream marks a new title (stations without titles in the
  stream split when YarixAmp shows one). A station that sends the title early or late moves the cut with it. The first
  song is caught midway: what plays before the station's first title goes into that song's file.
- The file type follows the audio itself, so a station that calls its MP3 stream AAC still gets `.mp3` files.
- A station that sends no song titles, or the same one all along, gets a new file every hour, named by the station
  and the time.
- Pause or Stop closes the file; Play starts a new one. A song that comes round again gets `(2)` after its name.
- When the station's server fails or drops the connection, the recorder reconnects a few times; the song goes on in
  a new file.
- HLS and other playlist-style stations can't be saved this way and are skipped (the reason is in the plug-in's log).
- Recording stops when you revoke network access.
