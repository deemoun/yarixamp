# Network audit

## Default behavior

The Swift client starts offline with a fresh profile. A session missing the connectivity setting
also starts offline. The app preserves an explicit choice in an existing profile.
Use **Preferences ▸ Setup ▸ Internet settings** to change it. Local playback,
local metadata, skins, playlists and cached radio listings work offline.

The Rust desktop starts offline on every launch. On macOS, **Connect Once**
allows one HTTP(S) stream, including linked M3U/PLS and HLS playlists,
live playlist reloads, initialization maps, audio segments, byte ranges
and AES-128 key requests. These may use other hosts. The Rust player keeps
the current 16-byte identity key in memory only. Playlist, initialization
and segment bodies are limited to 1, 2 and 16 MiB respectively.
Each request allows up to four redirects. Each hop
rejects embedded credentials and HTTPS downgrades. The station receives
the URL request and `Icy-MetaData: 1`. Prefer HTTPS. ICY station, genre,
bitrate and song information come from the same response. There is no
automatic directory refresh, artwork lookup, automatic reconnect or URL history.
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
The Linux and Windows desktop builds use `local-playback`. Skin changes read WSZ and
MSZ assets directly through the core archive loader. There is no skin catalog
request or automatic download. Settings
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

Local movies on the Rust desktop use file URLs and AVFoundation assets with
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

The Swift app and Rust core have no analytics, crash upload, update polling,
embedded web browser or Last.fm submission code. The video frame still reads
classic skin colors named after the Minibrowser.

## What can leave the Mac

| Feature | Trigger and destination | Data |
| --- | --- | --- |
| Streams and playlists | Open or play a URL while online. Playlists, redirects and HLS can select additional hosts. A playing station may reconnect. | URL, request headers, playlist and audio requests, byte ranges |
| Radio directory | Use Download list in the desktop or Refresh in the online fallback. Opening the directory only reads the local cache. | Directory requests to selected Radio Browser mirrors (all, de2, fi1 under api.radio-browser.info), somafm.com, dir.xiph.org or a custom URL. Search and language filters run locally. |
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
  requests and may use local playback relays.
- Remote opens a control listener for LAN clients and optionally Tailscale.
  It can expose track, playlist and playback state. Keep access codes enabled.

The macOS player launches plug-in tools under App Sandbox. Enabling a plug-in
does not grant network access. For a plug-in that requests access, enable
**Allow network when online for this session** in its preferences and turn on
Internet in Setup. This allows both outgoing connections and listeners.
Disable the plug-in or quit YarixAmp to forget the grant.

## Switching offline and local storage

The app invalidates its shared ephemeral HTTP session, tears down remote
playback and reconnects, blocks new stream and range requests, and tells
running plug-ins. Remote closes its listener and clients. Lyrics retries a
pending lookup locally and Auto-Tag cancels outstanding searches. Cancellation
cannot recall data already sent. OS services, mounted shares, cloud-backed
files and independent processes are outside this setting.

Open Location skips new history entries containing user information, queries or
fragments. The app omits raw URLs from track load and stream fallback logs. Paths may still contain secrets.
Playlists, bookmarks, the last track, library caches and custom source settings
can retain complete addresses for reuse. Avoid embedding credentials in URLs
and review files before sharing them. Existing history is preserved.

## Verification

Run `./build.sh test` with a fresh temporary home. The suite uses loopback
servers to check blocked requests, manual refresh, explicit online playback,
stream shutdown, Remote access and local playback. Run the individual plug-in
build scripts for their protocol and fixture checks. Build scripts can download
dependencies such as projectM and LAME independently of the app's settings.
The macOS desktop build uses the same SHA-256-pinned projectM source archive
as the fallback. Studio reads local presets only. The bundled engines run in
the player process, so install presets only from trusted sources.

### Packaged app on macOS

Build with `./build.sh release` and run `python3 scripts/audit_network.py` from
a logged-in desktop. The test opens the Release app in a temporary home with
muted output. It starts PID-filtered nettop before launching the player,
samples IP sockets with lsof, checks the first-run demo and session, and quits
the test instance. A separate curl process holds a loopback request open.
The test rejects runs where either monitor misses the control.

On macOS 27.2.1, the Release run covered first launch, the bundled 5.32-second
MP3 and idle time. Both monitors detected the control. Neither reported
player traffic or IP sockets. The earlier Debug coordinator check also found
no activity during idle and local WAV playback.

These samples can miss brief connections, DNS handled by system services,
delegated traffic and separate plug-in processes. No packet trace was taken.
The system requires administrator authorization for pktap. A future packet
test should cover the player and each plug-in separately, include effective
PIDs, loopback and physical interfaces, and verify a positive control.

## Desktop offline conversion

Disk Writer and CD ripping use system codecs for WAV, AIFF, FLAC, ALAC and AAC. An explicit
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
1.3 or later it passes a read-only local file on stdin and permits only the fd input
protocol. Legacy builds receive a local clone or copy and only the file
protocol. No local server is started. Both ffprobe and ffmpeg
require PluginHost role 0 even during radio playback. There is no system
FFmpeg fallback, automatic installation or download. The helper retains its
existing Music and cache entitlements. A single probe precedes on-demand conversion to
private four-second MP4 fragments under `~/Library/Caches/YarixAmp/Converted/`. Normal stop, cancellation,
failure and exit release the temporary files. A crash can leave files behind.

## App Sandbox prototype

The Xcode and Rust desktop builds each produce two signed executables from [PluginHost/main.c](PluginHost/main.c).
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
settings. A tool declaring playlist access receives a bounded snapshot.
Lyrics and tools requiring `track.file` get the local path of the current
track. Gain tools receive the requested local path and can receive local
paths in playlist snapshots. Remote media URLs and credentials stay out of
these fields. A permitted tool can share the data it receives.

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

The Swift client follows these rules.

- PluginHost runs converters, renderers and all plug-ins without an effective
  grant. It has no network client or server entitlement.
- NetworkPluginHost runs a general or DSP tool only when its package declares
  MacAmpPluginNetwork, the user grants access for this session and Setup is
  online. Switching offline suspends the grant. Switching back online restores
  it for this session. In-app package updates clear the grant.
- A change of role restarts the tool. The player gives it one second to quit
  before forcibly stopping an unresponsive network process. Unsaved state can
  be lost. An independently surviving descendant of an authorized process
  may retain its original rights.
- YarixAmp checks the effective grant before accepting a web enqueue, resolving
  a plug-in stream or fetching plug-in artwork. Revocation does not retract
  already queued addresses, downloaded bytes or requests the player started.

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

The Swift suite uses test-only helper copies with additional access to its
temporary home and read access to fixtures and built tools. It checks denied
converter traffic, a shell plug-in spawning curl, a session grant, offline
revocation, local Lyrics, DSP, conversion, export and lifecycle behavior.
Standalone plugin-check runs tools directly outside these profiles.

On macOS 27.2.1, separately staged Debug and Release helpers with their
original entitlements denied an ungranted TCP connection, allowed the same
loopback control with the network role, rejected a mismatched role, executed
a renderer from the installation directory and wrote to both cache roots.
Remote could not open a listener under the local role even when told it
was online. A Release child process failed to send a UDP datagram locally
without a grant and delivered it with the network role. Release also ran
the Modules, Chiptune and FFmpeg tools on MOD, NSF and WMA inputs using
the local role.

Before treating this as a security boundary, separate outbound and listening
permissions, bind grants to verified code identity, isolate caches and
containers per package, broker selected file access, and test direct and
delegated traffic including surviving descendants. Verify distribution
signatures and the oldest supported macOS version.
