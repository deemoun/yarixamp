# Jellyfin (gen_jellyfin)

**Version 1.0** · General Purpose plug-in · needs YarixAmp 0.20 · uses the network ·
[source](../../plugins/gen_jellyfin/)

Browse your Jellyfin music and playlists in YarixAmp's Media Library. Use the Playlist Editor to add selected songs to a Jellyfin playlist, change favorites or queue an Instant Mix.

## Connect

1. Open **YarixAmp → Plug-ins…**, enable **YarixAmp Jellyfin**, choose **Allow Network Once…**, then **Configure…**.
2. Enter the server's HTTPS address, including any subpath. For a server on this Mac you can also use an HTTP loopback address.
3. Choose **Quick Connect** and approve the code in a signed-in Jellyfin client. You can also enter your username and password and choose **Sign in**.
4. Open **Media Library → Jellyfin → All Music**. The first refresh may take a moment. Configure shows the connection status and a **Refresh Library** button.

<img src="../images/jellyfin-configure.png" width="400" alt="YarixAmp Jellyfin Configuration: enabled, the server address, Quick Connect, username and password, signed in as listener with 14 songs, Refresh Library and Disconnect">

## Browse and play

<p align="center"><img src="../images/jellyfin-library.png" width="820" alt="YarixAmp Library with the Jellyfin section in the tree: All Music, Artists, Favorites, Recently Added and the playlists Late Night, Morning Mix and Road Trip; All Music lists 14 songs with artist, title and album"></p>

The Library tree lists **All Music**, **Artists**, **Favorites**, **Recently Added** and each server playlist under **Jellyfin**. Click a branch to browse it, double-click to play it, or right-click for **Play** and **Enqueue**. Drag songs into the Playlist Editor to insert them where you drop. Open an artist to see their albums. Search covers the whole catalog, including genre and year. Clear it to return to the folder.

**Recently Added** lists up to 100 songs. The last complete catalog stays available for browsing and search offline. Playlists, favorites and playback need a connection. YarixAmp refreshes the catalog when you next browse after five minutes. Folders over 10,000 items appear in groups. A single Play or Enqueue operation can include up to 10,000 tracks.

## Right-click songs in the Playlist Editor

Select songs from the connected Jellyfin account. Right-click the selection and choose an action.

- **Add to Jellyfin Playlist...** opens **Jellyfin Playlists**. Choose a playlist and click **Add** with the number of selected songs. To make a new private playlist from the selection, enter a name and click **New**. Songs keep their order, including repeats.
- **Add to Jellyfin Favorites** and **Remove from Jellyfin Favorites** change the selected songs on the server.
- **Enqueue Jellyfin Instant Mix** adds up to 50 related tracks to the end of the queue. Select one song as the starting point.

## Manage playlists

Open **Window → Jellyfin Playlists**. Enter a name and choose **New** for an empty private playlist or **Save Queue** to save the current queue in order. Every queued song must belong to the connected account.

Click a playlist to open it. On an editable playlist, change its name and click **Rename**, or select an entry and use **Up**, **Down** or **Remove**. Click **Confirm** to remove the selected entry. **Back** returns to the list. Changes affect the server. If a change cannot be verified, check the server before retrying.

<img src="../images/jellyfin-playlists.png" width="413" alt="Jellyfin Playlists window with the Road Trip playlist open: Back, its name and Rename on top, six songs with one selected, Up, Down and Remove at the bottom">

## Privacy and playback

The login stays in the macOS Keychain. Saved tracks use account-specific identifiers. The plug-in passes audio and artwork to YarixAmp over a temporary local address and reports playback to Jellyfin once the playhead advances. **Disconnect** removes the saved login and catalog for that account and requests sign-out when online.

Tracks that need conversion to MP3 or come from a server without byte ranges must fit in 64 MiB and be ready within nine seconds.
