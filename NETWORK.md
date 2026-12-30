# Network audit

## Android

The app declares INTERNET. Launch, session restore, local playback, effects,
MediaStore scans, opening Radio or Skins and applying installed skins require
no requests. The player never reconnects automatically on launch.

Playlist import and folder scans resolve local entries only against selected
documents. A playlist cannot initiate a stream or grant access to another
content provider. Exports contain relative paths. Android document providers
manage their own storage and may sync files independently of the player.

The Android Auto browser returns local display metadata and opaque queue
or index IDs to approved clients. It never publishes document URIs.
Android voice queries are matched against the local index. The operating
system or voice assistant handles speech recognition independently.
The home screen widget, notification and system session may display track
titles, artists, station titles and local artwork. No cover lookup uses
an external image service.

- Opening **About** is offline. **Repository** and **Check for updates**
  open the project or its latest public release on GitHub in the browser
  only on request. The browser handles the connection and any cookies.
- **Radio → Search** sends the station name to
  `https://de2.api.radio-browser.info/json/stations/search` (50 results, 1 MiB).
  Choosing a station or **Play URL** starts the Rust tuner. It requests the
  HTTP(S) stream, redirects and any referenced playlist, HLS segments and
  keys. HTTP is unencrypted. The stream can continue in the background.
  AAC and HE-AAC decoding uses Android MediaCodec. The tuner sends encoded
  frames to the decoder and keeps the station URL private. Local transitions
  only inspect the next queued document. ReplayGain reads local tags.
  Restart audio engine on a playing station or Play after a route change
  reconnects to the selected stream. Its address stays in memory only until
  Stop or a change of source. Stop cancels the tuner. The queue contains only
  local documents. Station and track titles can appear in system controls.
  URLs are not saved.
- **Skins → Import** requests a local document. Preview and installation
  use the selected bytes only. The app keeps no persistent URI grant.
- **Skins → Online** requests a classic page from
  `https://skins.webamp.org/graphql`. Classic searches and page changes
  send the query, offset and page size. Each page requests up to 12 PNG
  thumbnails from `https://r2.webampskins.org/screenshots/<id>.png`
  (1 MiB each, up to 550×696). Only classic rows explicitly marked safe qualify.
- **Modern · WAL** requests the filename index from the same GraphQL host
  in batches of 1,000 (16,000 entries maximum, 256 KiB per GraphQL response).
  WAL search and paging use that in-memory index. The Museum supplies unrated
  WAL entries with a null rating. The app labels these and rejects flagged
  entries, missing rating fields and IDs other than 32 hexadecimal characters.
- Selecting a WAL, previewing a classic skin without a thumbnail or installing
  a classic skin can request `https://r2.webampskins.org/skins/<id>.wsz`
  or `.wal` (8 MiB). Installed archives can be read locally.
  The original Classic archive has a separate 128 KiB limit and SHA-256 pin.
  WAL installs reuse the preview bytes. The app never executes skin scripts.
  Catalog and archive downloads reject redirects.

## Default behavior

The Windows tray uses the local notification area. The Linux tray registers
a StatusNotifierItem and DBusMenu on the local Unix session bus. The icon
and menu are bundled data. Tray clients can invoke the fixed menu commands,
including Quit. Open Files displays a local picker and accepts no path or
URL from the client. The tray does not publish track or profile details.

System media controls use macOS Now Playing, Windows SMTC or the Linux
user's local D-Bus session. No IP listener or external service is required.
Other clients of the session bus can read playback metadata and send
transport requests. The system may show the title and artist on a lock
screen. YarixAmp does not provide the file location, radio URL or artwork
URL to the system. The MPRIS OpenUri method rejects all requests. Use
the file manager or the player to open media.

The Linux desktop uses a local abstract Unix socket for file manager
requests. It opens no IP port. Both peers check the effective user ID.
Each profile accepts batches of local paths up to 256 KiB. Empty requests
activate the player without changing the queue. Smoke tests, benchmarks
and isolated decoders do not start this listener.

Windows and Linux local movie playback passes a file handle to a restricted
FFmpeg build through custom read and seek callbacks. The build has networking
and all URL protocols disabled. The reader rejects nested opens and checks
the linked protocol list before decoding. For local H.264, HEVC and AAC, Windows
opens a file byte stream with Media Foundation. Linux uses an installed
GStreamer pipeline with a numeric descriptor path, explicit demuxer and
local appsink. macOS uses local Apple media APIs. No OS decoder receives
a stream URL. YarixAmp never fetches codecs or invokes an installer.
Sidecar subtitles use the existing local file policy.

**Support YarixAmp** is a local invitation shown once per desktop profile.
An empty `support-prompt-answered` file prevents repeats regardless of the choice.
Only choosing support in the invitation, menu or About opens
[the developer's support page](https://yarygintech.com/support-work/) in
the default browser. No profile data, tracking parameters or payment details
are sent by the player.

**WebAssembly EQ** is excluded from standard builds. Experimental builds grant it no network access. The in-process
interpreter links no imports, WASI or native tools. Each explicit preview gets
only band numbers and EQ gains. No playlist, PCM, metadata, paths, credentials
or URLs enter the guest. The host reads the selected local module and stores
a private copy only on confirmation. Android requests local documents only.
The picker and document provider operate outside the interpreter.

Only sessions started with `--plugin-catalog` expose **Settings → Plug-in catalog**. It searches an embedded index. Only **Get from
GitHub…** requests the selected ZIP from
`https://github.com/deemoun/yarixamp/releases/download/<catalog-tag>/<archive>`.
GitHub and its asset delivery service receive the IP address, request path
and standard headers. Searches, profile paths and installed IDs stay local.
The client permits two HTTPS redirects, 20 seconds and 32 MiB. A pinned
SHA-256 check precedes extraction. The local folder action never falls back
to a network request. An HTTP 404 suggests the local ZIP option without
requesting another release or retrying automatically. Installing a plug-in
grants no network access.

**Check for Updates** and **Check GitHub now...** first read
`https://raw.githubusercontent.com/deemoun/yarixamp/main/.github/updates.json`
(up to 4 KiB). A valid policy selects one GitHub API request to
`https://api.github.com/repos/deemoun/yarixamp/releases/latest` or
`https://api.github.com/repos/deemoun/yarixamp/releases/tags/<tag>`
(up to 128 KiB). Each request uses HTTPS, a 20-second timeout and no redirects.
If either request fails or the policy is invalid, the check ends without
recommending a release. See the [release rules](DISTRIBUTION.md#desktop-update-policy).

Automatic checks use the same requests only after explicit opt-in. The local
prompt appears once per profile. Dismissal keeps checks off. Enabling checks
starts one immediately, then every 1, 7 or 30 days while running, including
an overdue check on launch. Failed attempts wait for the next interval.
Turning checks off suppresses pending automatic results. An in-flight request
can finish. No background service runs after quit. The profile's `updates.json`
stores consent, the last attempt time and the last automatically announced
version. Importing settings cannot enable automatic checks.

GitHub receives the IP address and standard HTTP headers. The installed version
and release assets are compared locally. Only a nonempty uploaded desktop
package matching the version, OS and CPU can trigger a notification.
Skipped versions and missing downloads do not mark a version as announced.
Only confirming the update prompt opens the selected release at
`https://github.com/deemoun/yarixamp/releases/tag/<tag>` in the default browser.
The tag must be a stable version, optionally prefixed by `v`. The player
ignores release links and never downloads an installer.

**Get Classic** in the Skins menu or Settings requests one fixed
[Skin Museum archive](https://r2.webampskins.org/skins/2f245e741b6bd4e1a122a28489f0c7b7.wsz)
over HTTPS only when the local file is missing. The host receives the IP
address and standard HTTP request headers. No playlist or profile data is sent.
macOS uses the system HTTPS client with user curl configuration disabled.
Linux and Windows use ureq. The download allows 20 seconds, 128 KiB and no redirects. The pinned SHA-256
must match before installation. Startup, hotkeys and subsequent selections
use local files only. No skin catalog request or download retry runs automatically.

**Get Winamp Modern** uses the same explicit download policy with a fixed
[WAL archive](https://r2.webampskins.org/skins/aeb178ce767a7783b4926453e89f6a2a.wal)
and an 8 MiB limit. Verify the pinned SHA-256 and static skin before saving.
Selecting an installed copy requires no request. Never run MAKI scripts.

**Skin Museum** opens its Installed view offline. Local searches and previews
read the profile's Skins folder and bundled Afterglow.

**Classic online** searches and page changes send the entered query
and offset to `https://skins.webamp.org/graphql` (128 KiB response limit).
The query requests classic results with the Museum's NSFW filter enabled.
Each page loads up to six PNG previews (1 MiB each) from
`https://r2.webampskins.org/screenshots/<id>.png`. **Install & apply** requests
one missing `https://r2.webampskins.org/skins/<id>.wsz` (8 MiB maximum,
128 KiB for pinned Classic). Only hexadecimal Museum IDs enter these URLs.

**WAL online** retrieves the modern filename index from the same GraphQL
endpoint (up to four 1 MiB responses). WAL searches filter that index in
memory without sending the query. Results flagged NSFW are excluded, but
unrated uploads can appear. Each requested page previews up to six missing
`https://r2.webampskins.org/skins/<id>.wal` archives (8 MiB each). The
preview uses only local XML and graphics. Scripts, remote resources and
external engines are never loaded. Installation saves the validated bytes
from that page without a second request. Installed skins work offline.

The player validates the archive and main bitmap before a no-overwrite
installation. Only Classic has a pinned SHA-256. All requests use the same
20-second timeout and no redirects. The services receive the IP address and
standard request headers. No playlist, local filename or profile information is sent.
Search text and remote previews stay in memory. Closing or switching pages
discards old results and stops scheduling their remaining previews. Requests
already in flight and explicitly started installations can finish.

About displays the project URL locally. Choosing **GitHub** opens the
project page in the default browser.

Media playback starts offline on every launch. Every desktop asks before
connecting to one HTTP(S) stream, including linked M3U/PLS and HLS playlists,
live playlist reloads, initialization maps, audio segments, byte ranges
and AES-128 key requests. These may use other hosts. The Rust player keeps
the current 16-byte identity key in memory only. Playlist, initialization
and segment bodies are limited to 1, 2 and 16 MiB respectively.
Each request allows up to four redirects. Each hop
rejects embedded credentials and HTTPS downgrades. The station receives
the URL request and `Icy-MetaData: 1`. Prefer HTTPS. ICY station, genre,
bitrate and song information come from the same response. There is no
automatic directory refresh, artwork lookup or automatic reconnect at startup.
During desktop playback, temporary connection errors and HTTP 408, 500,
502, 503 or 504 may trigger three retries after 0.5, 1 and 2 seconds.
This applies to opening a stream, fetching an HLS part or reload, and
reopening a broken episode response. Byte ranges are checked against the
original size and a changed ETag stops playback. A server ignoring Range
can require reading the file again up to the saved byte.
An apparent live radio disconnection can reopen the selected URL, including
redirects and linked playlists. The three-attempt radio budget resets after
30 seconds of stable audio. Paused radio still buffers. Stop, switching
sources or quitting cancels pending retries. A request already in flight
may take until its read timeout to return. No retry is saved across launches.
The desktop stream playlist retains up to 32 explicitly opened URLs in RAM
until Stop, Back or the end of playback. Choosing an entry or using Next
or Previous can request it again. Seeking can reopen the selected URL and
request additional ranges or HLS segments. Live timeshift retains up to
32 MiB of PCM in memory. With session and position saving enabled, the
session stores at most 64 SHA-256 URL fingerprints and episode positions.
A fingerprint can be matched against a known URL. No URL is restored or
requested from this data.
Desktop reads the local podcast index at startup to match offline copies
to feed speeds. OPML import reads a local file and never follows links or
fetches feeds. Export writes only feed titles and public URLs. Review URLs
before sharing. The profile's podcast-speeds.json stores up to 4,096 feed
or direct episode URL fingerprints and percentages on clean exit. Saved
episodes retain feed fingerprints in podcasts.json after unsubscribe. New
profiles have no preset feeds. Subscribe and Refresh fetch one RSS feed on request
(up to 4 MiB). No automatic polling, image lookup or episode prefetch occurs.
Stream follows the radio rules above. Download requests the selected audio
enclosure only (up to 512 MiB). Requests use the same redirect limits and
HTTPS policy. Redirects and enclosures may point to other hosts.

Unlike temporary stream entries, subscribed feed and episode URLs, titles,
dates and sizes are stored in the profile’s podcasts.json (16 MiB limit).
Use public links only. Query strings and embedded credentials are excluded,
but paths can still identify users. Downloaded audio and its index entries
survive unsubscribe. Play offline uses the local file only. Confirmed
downloads run sequentially. Canceling the active request lets the next
confirmed download start. The pending queue is never restored at launch.
Session restoration stores up to 4,096 played episode URL fingerprints.
Downloaded copies share the same position fingerprints as streams.
Deleting a copy keeps this history. No listening data is sent to a feed.

Only encoded audio frames go to the installed AAC decoder. It receives
no station URL, playlist, credentials or HLS key. Radio playback does not
write temporary audio files or request codecs. The separate Radio Recorder
requires an explicit grant and recording action.
Pause can still fill the audio buffer. Stop drops the tuner and blocks
further reads and redirects. An in-flight operation can finish or time out.

On macOS, opening **Media Servers** or the library sends no requests.
**Connect** contacts the entered Subsonic server. Authentication uses a
fresh salt and the Subsonic token derived from the password. Prefer HTTPS
because HTTP exposes the username, token, searches and media to the network.
**Discover** sends one SSDP search and listens for three seconds. Only
private, link-local or loopback IPv4 senders advertising their own address
are listed. Opening a result fetches its description and browses its root.
Control, audio and artwork URLs must stay on that IP without HTTPS downgrade.

Server requests bypass proxies and refuse redirects. Catalog and artwork
responses are limited to 8 MiB each. Playback can fetch additional ranges
while paused or advance to another queued track. File Info can fetch artwork.
Closing the panel keeps the session active. Disconnecting, reconnecting or
starting discovery invalidates the previous session and removes its queued
tracks. An in-flight request can finish or time out. No credentials, server
URLs or server queue entries are saved for restoration. No old accounts are
imported. Servers without range support use a temporary file up to 512 MiB.

Opening **Radio directory**, changing source and searching use only the
desktop SQLite cache. **Download list** requires confirmation for one update
from Radio Browser (all, de2 and fi1 mirrors under api.radio-browser.info),
somafm.com, dir.xiph.org or a custom HTTP(S) URL. Retrieval may follow
redirects. No search terms are sent. Up to 5,000 stations per provider,
including full URLs, are saved in plaintext in the profile's library.sqlite.
Use public lists only. A failed update keeps the previous list. Choosing a
station still requires a separate connection confirmation.

Explicit bookmark creation or import stores station URLs in plaintext
in `bookmarks.json`. URLs containing queries or fragments cannot be saved.
Avoid tokens in URL paths. Loading, importing or displaying radio bookmarks
never requests their URLs. Opening one still requires **Connect Once**.
All desktops share the live playback code. Skin changes read WSZ, MSZ
and WAL assets directly through the core archive loader. Online browsing is opt-in. Settings
and sessions reject remote URLs and UNC paths. Startup reads the selected
skin locally and restores queue metadata without opening audio files.
The desktop library uses the profile's local SQLite database. Folder scans
run on request or when **Rescan folders at startup** is enabled locally.
The startup option defaults to off and settings imports cannot enable it.
Remembered searches stay in the desktop profile. Random skin selection,
when enabled, reads the selected local skin folder during playback. Search runs against indexed metadata with no online
lookups or cover downloads. Files on
mounted network drives can still cause operating system network traffic.

The macOS desktop reads mounted Audio CD tables locally. Autoplay starts
disabled. Only **File → Audio CD… → Look Up** requests metadata from
`https://musicbrainz.org/ws/2/discid/`. It sends the disc ID, track offsets,
lead-out and app version. The request has a 15-second timeout, a 2 MiB
response limit and no redirects. Mounting, playing, ripping and ejecting
a disc do not initiate metadata requests. No CD lookup runs on startup.

The Rust macOS desktop passes the playing track label, duration, elapsed
time and playback rate to the system Now Playing service. macOS may show
these on the lock screen or connected accessories. Stop clears the entry.
Global shortcuts are opt-in and use Carbon to register specific combinations.
Neither feature adds an application network endpoint or keyboard monitor.

Local movies on macOS use file URLs and AVFoundation assets with
external references forbidden for both audio and picture. SubRip discovery
only considers adjacent regular files with the movie's name. No online
subtitle search, artwork requests or codec downloads are added.

The standalone CLI does not read Mac preferences. Only `--stream URL`
(including `--check --stream URL`) opens a stream. It requests HTTP(S) audio or a playlist,
including the HLS resources described above. It follows up to four redirects and requires HTTPS for redirects
from HTTPS. It requests no ICY metadata and skips any interleaved records.
URLs with embedded credentials are rejected. Avoid secret query strings
because command arguments may appear in process listings or shell history.
Local playlists do not opt into streaming.

The desktop and CLI have no analytics, crash upload, update polling,
embedded web browser or Last.fm submission code. The video frame still reads
classic skin colors named after the Minibrowser.

## What can leave the Mac

| Feature | Trigger and destination | Data |
| --- | --- | --- |
| Support | Explicit browser visit to yarygintech.com | Browser IP and headers, browser cookies may apply |
| Updates | Manual or opt-in scheduled check at raw.githubusercontent.com and api.github.com, optional browser visit to github.com | IP and HTTP headers, browser cookies may apply on the releases page |
| Streams and playlists | Open or play a URL while online. Playlists, redirects and HLS can select additional hosts. | URL, request headers, playlist and audio requests, byte ranges |
| Radio directory | Use Download list in the desktop. Opening the directory only reads the local cache. | Directory requests to selected Radio Browser mirrors (all, de2, fi1 under api.radio-browser.info), somafm.com, dir.xiph.org or a custom URL. Search and language filters run locally. |
| Audio CD metadata | Select **Look Up** in the desktop Audio CD dialog to contact musicbrainz.org once. | Disc ID and table of contents |
| Subsonic | Connect, browse, search, play or open File Info. | Username, salt, token, search terms, track and artwork identifiers, ranges |
| UPnP / DLNA | Discover, then explicitly open a result, browse, play or open File Info. | UDP multicast to 239.255.255.250 port 1900, device descriptions, SOAP requests, covers and audio |
| External links | Click a project, plug-in or skin link. macOS opens the chosen browser independently of the player's offline preference. | The destination URL and the browser's own cookies and headers |

All contacted hosts can see a source IP address. Prefer HTTPS. The configured
HTTP proxy applies to YarixAmp URL sessions. AVPlayer, multicast, external
programs and plug-ins may use separate network settings.

## Optional executables

The following integrations require separate plug-in installation and activation.
The host sends the offline flag at startup and on settings changes. Depending
on their capabilities, plug-ins can receive full track URLs, local paths and
playlist metadata even when the player is offline.

- Lyrics can send track metadata to lrclib.net after local lookup. Auto-Tag
  sends recording searches to MusicBrainz on request.
- Discord publishes playback metadata through the local Discord client.
- Radio Recorder reads a second copy of a stream. SHOUTcast Source sends
  encoded audio and station information to a configured server.
- Plex can contact plex.tv, its sign-in page and the selected server. Jellyfin
  uses the configured server. Both handle credentials, catalog data and media
  requests. Both use random loopback playback addresses, keep access
  tokens in upstream headers and reject redirects. The shared relay reads
  512 KiB ranges and caps a non-seekable response at 64 MiB. Plex checks
  server identity before sending a token. Jellyfin permits HTTP only on
  loopback. With an explicit network grant and a signed-in account,
  Jellyfin reports playback to that server after the position advances.
  Quick Connect polls the selected server with a temporary pairing secret.
  Sign out in the plug-in before removing it to delete service logins from
  Keychain. These are separate from host-managed password fields.
- Remote opens a control listener for LAN clients and optionally Tailscale.
  It can expose track, playlist and playback state. Keep access codes enabled.

Both `.yarixplugin` and `.macampplugin` use the same permission checks.
Rust Core validates capabilities and plug-in URL ownership. Resolving a
track or requesting its details requires the owning process and a live
network grant. The macOS adapter enforces isolation through signed helpers.
Windows and Linux launch general tools only on **Start** in Settings →
Plug-ins or with an explicit `--plugin` argument. Installed tools default to
no metadata access and no transport control. Each grant lasts until stop,
failure, removal or exit. The command-line option grants both for its session. Each launch is offline, even for a manifest with
`network: true`. Linux requires system Bubblewrap and separate namespaces.
Windows uses a fresh AppContainer without network capabilities and a
single-process job. Failed isolation never triggers an unrestricted retry.
The child can receive display metadata and playback state and can control
transport. It receives neither a media file path nor a station URL.
Do not load untrusted tools. Isolation does not prevent resource exhaustion
or misuse of the transport controls.
The JSON `network` flag declares a request. It cannot grant access. Converters
always use the offline helper. Replacement clears all grants.

The macOS player runs plug-in tools under App Sandbox. **Allow Network Once**
permits both outbound connections and listeners for a network plug-in until
revocation or quit. A tool requesting `radio.record` with this grant also
receives the public station URL to open a second connection. URLs with
credentials, queries or fragments are withheld. A path can still contain a
secret. Only grant access to trusted packages. Revocation cannot retract
data already sent.

## Verification

Run `./build.sh test` with a fresh temporary home. The suite uses loopback
servers to check blocked requests, manual refresh, explicit online playback,
stream shutdown, Remote access and local playback. Run the individual plug-in
build scripts for their protocol and fixture checks. Build scripts can download
dependencies such as projectM and LAME independently of the app's settings.
The macOS desktop build uses a SHA-256-pinned projectM source archive. Studio reads local presets only. The bundled engines run in
the player process, so install presets only from trusted sources.

### Packaged app on macOS

Build with `./build.sh release` and run `python3 scripts/audit_network.py` from
a logged-in desktop. Set `YARIXAMP_TEST_APP` to the absolute path of an
extracted desktop bundle to audit that exact package. The test launches a copy of the Release app with a
temporary portable profile and samples idle network activity with nettop
and lsof. Both monitors detected the separate loopback control for
the phase 8 build and the phase 9 extracted arm64 ZIP. Neither reported
IP traffic or open IP sockets for the player.

These samples can miss brief connections, DNS handled by system services,
delegated traffic and separate plug-in processes. No packet trace was taken.
The system requires administrator authorization for pktap. A future packet
test should cover the player and each plug-in separately, include effective
PIDs, loopback and physical interfaces, and verify a positive control.

## Desktop offline conversion

Disk Writer and CD ripping use system codecs for WAV, AIFF, FLAC and ALAC. An explicit
MP3 or Ogg Vorbis export checks the installed or bundled FFmpeg encoder manifest
and runs FFmpeg under the same offline PluginHost (role 0) as movie conversion.
It inherits a staged WAV on stdin and a new output file on stdout. Only the
pipe protocol is enabled. No source or destination path is passed as an argument.
The helper retains its existing Music and cache entitlements. A missing or
rejected helper fails the export. There is no network or system FFmpeg fallback.

### Movies

On macOS only, playing a supported non-native movie invokes the installed or
bundled FFmpeg converter. The desktop validates its converter manifest, stages
the offline helper, tools and libraries in a temporary folder. With plug-in
1.5 it passes a read-only local file on stdin and permits only the fd input
protocol. Older converters without the open codec marker are rejected. No local server is started. Both ffprobe and ffmpeg
require PluginHost role 0 even during radio playback. There is no system
FFmpeg fallback, automatic installation or download. The helper retains its
existing Music and cache entitlements. A single probe precedes on-demand conversion to
private four-second MOV fragments under `~/Library/Caches/YarixAmp/Converted/`. Normal stop, cancellation,
failure and exit release the temporary files. A crash can leave files behind.

## App Sandbox prototype

The Mac build produces two signed executables from [PluginHost/main.c](PluginHost/main.c).
Each verifies its App Sandbox and network entitlements and the requested role
before replacing itself with the tool via execv. The inherited pipes carry
the existing plug-in protocol. A failed launch has no unsandboxed fallback.
The app itself stays outside App Sandbox.

The Rust desktop starts enabled general tools offline on each launch.
Only an enabled tool declaring `MacAmpPluginNetwork` can request a role
change through **Allow Network Once…**. User confirmation restarts it
with both client and server access. Revoking restarts it offline. A crash,
disable, replacement or quit ends the grant. No network grant is saved.
Radio and media server connections do not change these permissions.
The desktop sends playback details, opaque track IDs and the tool's own
settings. Only the originating process receives its own plugin:// addresses
in track events, menu selections and playlist pages. Other tools receive
opaque IDs. A tool declaring playlist access receives a bounded snapshot.
Lyrics and tools requiring `track.file` get the local path of the current
track. Gain tools and tags.reread tools can receive local
paths in playlist snapshots. Remote media URLs and credentials stay out of
these fields. The separate stationURL field requires the radio.record grant
described above. A permitted tool can share the data it receives.
A tags.review tool can propose metadata after Apply. The player checks the
active playlist, asks for confirmation and performs each verified write.
Network tools retain read-only Music access.

Only tools declaring `playlist.selection` or `menu.items` receive selected
local paths via selection events or user-triggered menu actions respectively.
Library tools receive folder IDs, search text and offsets. The desktop asks
the current tool for the audio URL only with an active network grant. It
accepts HTTP(S) without embedded user credentials or fragments and uses
the server reader with redirects disabled. Query tokens remain in memory.
Revoking the grant disconnects the catalog and drops its queued tracks.
A requested cache is temporary and inside the shared plug-in cache area.

Secret settings default to session memory. **Remember in macOS Keychain**
stores an individual password under `com.deemoun.YarixAmp.desktop.plugins`,
scoped to the profile path, installation UUID, plug-in ID and setting key.
The registry stores only the remembered field names. The enabled tool
receives its own passwords in settings, including when offline. Only trust
tools that may have those credentials. Replacing or removing the managed
copy deletes its saved passwords. Moving a portable profile changes its
Keychain identity. Clear saved passwords before moving it.

Lyrics reads embedded text and LRC locally. Only after an explicit grant,
a miss can send artist, title and duration to `https://lrclib.net/api/get`
and a search query to `https://lrclib.net/api/search`. Responses are limited
to 2 MiB with a 15-second timeout and redirects disabled. The tool skips
streams. Notifications, ReplayGain, Enhancer and decoder packages need no
network. Notification Center may display the track title and artist.
Remote codes and links are session-only in the desktop. Remote binds its
HTTP listener only after **Allow Network Once…**. Revocation stops the tool.
LAN traffic uses HTTP, including the access code and session cookie. Use
only a trusted network. The optional 100.64.0.0/10 range is shared with
carrier NAT and does not establish a device identity. Keep codes enabled.
The browser receives the complete paged playlist without file paths or
resolved URLs. The host gives paths to tools requiring `tags.reread` and
limits rereads to local entries already in the playlist.
When requested, the server reader fetches artwork from resolved or
track-info HTTP(S) addresses with the same connection lifetime and an
8 MiB response limit. These addresses are never added to the playlist.

A DSP tool can access the playing audio through a temporary file under
`Library/Caches/YarixAmp/Plugins`. The player exchanges PCM on a worker,
checks frame counters and uses original samples if processing is late.
The shared cache remains readable to other sandboxed tools. Renderer input
copies and temporary WAV or FLAC outputs use the Converted cache.
Renderer metadata probes and numbered songs use the same offline helper.
Opening a library selection can run these probes. Scanning only indexes files.
The desktop permits file enqueue only for paths already in the local
playlist. Web and owned plug-in entries require the current process's
network grant. They use the same temporary connection as library tracks.
Enqueue alone makes no HTTP request and cannot replace a different server.

The desktop uses a local socket pair for stdin and stdout. It bounds
incoming commands at 1 MiB, processes up to 20 per second and replies
with up to ten errors per second. More than 64 lines in one second or
an oversized input terminates the tool. Outgoing pages stay below 64 KiB.
A partial line or blocked write
times out after two seconds of inactivity. Silence alone is valid for API 1.
It terminates the process group on shutdown, retries offline tools once
and disables a second failure or an online failure. The signed probe in
`scripts/fixtures/plugin_probe.c` checks both roles against a loopback
listener. This does not establish isolation from every local service.

### File access and compatibility

The helper is copied into a private temporary directory before launch because
secinitd failed to resolve the build under Documents on the test Mac.
The profiles allow reading Music and the installed plug-ins directory. They
allow writes to plug-in and conversion caches through temporary exceptions.
For other decoder inputs, the player copies the selected regular file into
the helper directory. Large files can require extra disk space and copying
time. For desktop audio exports the player owns the staging folder inside
the selected destination and supplies file descriptors to the encoder.

The two roles have separate container homes. Tools in one role share a
container. Both roles share the allowed cache directories. This prototype
does not isolate plug-ins from one another. Avoid storing secrets there.
External sidecars, custom recording folders, direct tag writes, Keychain,
Discord IPC and tools depending on the user's PATH may require adaptation.
Only install trusted plug-ins.

### Verification and remaining work

Standalone plugin-check runs tools directly outside these profiles.

On macOS 27.2.1, separately staged Debug and Release helpers with their
original entitlements denied an ungranted TCP connection, allowed the same
loopback control with the network role, rejected a mismatched role, executed
a renderer from the installation directory and wrote to both cache roots.
Remote could not open a listener under the local role even when told it
was online. A Release child process failed to send a UDP datagram locally
without a grant and delivered it with the network role. Release also ran
the Modules, Chiptune and FFmpeg tools on MOD, NSF and WavPack inputs using
the local role.

Before treating this as a security boundary, separate outbound and listening
permissions, bind grants to verified code identity, isolate caches and
containers per package, broker selected file access, and test direct and
delegated traffic including surviving descendants. Verify distribution
signatures and the oldest supported macOS version.
