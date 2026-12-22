# SHOUTcast Source (dsp_sc)

**Version 1.0** · DSP/Effect plug-in · needs YarixAmp 0.18 · uses the network ·
[source](../../plugins/dsp_sc/)

Your own internet radio station, as Winamp's SHOUTcast Source DSP made it: what YarixAmp plays goes, as MP3, to a
SHOUTcast or Icecast server, and anyone can tune in with a link. The track's title goes along, so listeners see what
plays.

## What you need

A streaming server and its source password: one you run yourself ([Icecast](https://icecast.org) is free, on a home
server, a NAS or a small VPS) or a hosting plan for internet radio. YarixAmp is only the source; the server is what
listeners connect to.

## Turning it on

Install the plug-in and choose it in **Preferences ▸ Plug-ins ▸ DSP/Effect**, then press **Configure**:

| Setting | What to type |
|---|---|
| Server | Icecast 2, or SHOUTcast 1 (a SHOUTcast DNAS, or another server's SHOUTcast source port) |
| Address, Port | The server's address and its port, 8000 by default. SHOUTcast 1 takes the source on the next port up, as in Winamp |
| Mount (Icecast) | The stream's name on the server, `/stream` by default |
| User (Icecast) | `source`, unless your server gave you another |
| Password | The server's source password. YarixAmp keeps it encrypted for this Mac |
| Stream name | What listeners see as the station's name |
| Bit rate | 128 kbps fits most; MP3, stereo |
| List in the server's directory | Off by default: the station stays private, only people with the link hear it |

**Status** at the top says what happens: *On air* with the link to listen to, and a QR code to open it on a phone,
or why it isn't on air (wrong password, server not reachable).

<img src="../images/shoutcast-source-configure.png" width="400" alt="SHOUTcast Source Configuration: On air with the listen link and its QR code, and the server settings">

## How it behaves

- It doesn't change the sound you hear: YarixAmp plays as before, the stream is a copy. A slow server can't stutter
  your music.
- While YarixAmp is paused or stopped it sends silence, so listeners stay connected; play again and they hear it.
- A lost connection is tried again every 10 seconds.
- **No Internet connection available** (Preferences ▸ Setup ▸ Internet settings) takes the station off the air.
- It is the one DSP/Effect plug-in in use, as in Winamp: choosing the Enhancer stops the broadcast. To stop,
  choose another DSP/Effect or none.
- Listeners hear the stream 5–10 seconds behind you, as with any internet radio: Icecast hands a new listener
  the last few seconds at once (`<burst-size>` in `icecast.xml`, 64 KB, about 4 seconds at 128 kbps), and their
  player buffers a few more. YarixAmp's own part is a fraction of a second.

## Titles in Cyrillic and other alphabets

Icecast keeps an MP3 station's titles in Latin-1 unless told otherwise, so Cyrillic, Greek or Chinese letters turn
into codes like `&#1050;&#1080;&#1085;&#1086;` on the server's page and in listeners' players. YarixAmp sends the title
right (UTF-8); the fix is one line in the server's `icecast.xml`, a mount for your stream with its charset:

```xml
<mount type="normal"><mount-name>/stream</mount-name><charset>UTF-8</charset></mount>
```

Put your own mount in place of `/stream`, next to the other `<mount>` sections, and restart Icecast. A SHOUTcast 1
server has no such setting: keep its titles in Latin letters.

Only stream music you have the right to share: a public station needs a licence in most countries.
