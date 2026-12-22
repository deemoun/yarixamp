# Plex (gen_plex)

**Version 1.0** · General Purpose plug-in · needs YarixAmp 0.19 · uses the network ·
[source](../../plugins/gen_plex/)

Plays the music on your [Plex Media Server](https://www.plex.tv) from the Media Library: its music libraries, playlists and search.

<p align="center"><img src="../images/plex-library.png" width="640" alt="The Media Library with a Plex playlist open: music libraries and playlists under Plex, and the playlist's tracks"></p>

## Turning it on and signing in

1. Open **Preferences → Plug-ins → General Purpose**, select **YarixAmp Plex** and press **Configure**.

   <img src="../images/plex-enable.png" width="480" alt="Preferences, Plug-ins, General Purpose with YarixAmp Plex 1.0 [gen_plex] selected, and the Configure button">

2. Check **Enable YarixAmp Plex** and press **Sign in...**. Plex's page opens in your browser: sign in there and allow YarixAmp.
3. Configure then shows `Signed in: <your server>`.

   <img src="../images/plex-configure.png" width="400" alt="YarixAmp Plex Configuration: enabled, Signed in: Living Room Server, with the Sign in and Sign out buttons">

YarixAmp never sees your password. What Plex gives the plug-in is kept in the macOS Keychain. **Sign out...** forgets it on this Mac; to revoke it, remove YarixAmp from the authorized devices of your Plex account.

## Browse and play

The Library tree lists your music libraries and audio playlists under **Plex**. Click one to open it, double-click to play it, or right-click for **Play** and **Enqueue**. A library has its artists, an artist the albums by year, and an album its tracks. Search looks in the titles, artists and albums of every music library and shows up to 500 tracks.

<p align="center"><img src="../images/plex-artists.png" width="640" alt="The Media Library with the Music library under Plex open on its artists"></p>

A playlist saved with Plex tracks has only their numbers and a code for the server, never an address or a key. The tracks play as long as you're signed in to the same server.

## At home and away

The plug-in gets the server's addresses from plex.tv and uses the first that answers, so it works on your home network and, if the server allows remote access, anywhere else. When the Mac changes networks, the next request looks for the server again. Only HTTPS addresses are used, and Plex's relay isn't.

## Good to know

- The original file is played, seekable and not converted: MP3, AAC / M4A, FLAC, WAV, AIFF and CAF. Other types, such as Ogg and WMA, show a message instead.
- **File info** (⌥3) shows the tags, cover and file details the server has, from YarixAmp 0.20. They can't be edited from YarixAmp.
- With several servers on the account, the first one you own is used.
- What you play isn't reported to Plex.
