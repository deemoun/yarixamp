# Remote (gen_remote)

**Version 1.2** · General Purpose plug-in · needs YarixAmp 0.15 · uses the local network ·
[source](../../plugins/gen_remote/)

A web page that shows what YarixAmp plays and controls it from a phone, a tablet or another computer on the same Wi-Fi.
Nothing to install on the phone: open the link or scan the QR code.

<details>
<summary>Screenshots: the page on a phone and on a computer</summary>
<p align="center">
  <img src="../images/remote-phone.png" width="200" alt="YarixAmp Remote on a phone: the time display, title, volume and balance, the position bar, transport buttons, the equalizer curve and the playlist">
  <img src="../images/remote-desktop.png" width="600" alt="YarixAmp Remote in a computer's browser: now playing, the equalizer and the playlist in one frame">
</p>
</details>

## Turning it on

Enable **Use the system Internet connection** in **Preferences ▸ Setup** first.
Switching offline stops the listener and disconnects clients, including LAN clients.

1. Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose**.
2. Click **Configure** and select **Allow network when online for this session**.
   Wait for the plug-in to restart. Scan the QR code with the phone's camera, or copy the
   link into a browser on another computer.
3. The first visit with the code in the link remembers the device, so later the plain address is enough.

## The page

- **Now playing**: time as on the player's display (tap it to switch elapsed / remaining), the title marquee that
  scrolls as the player's does, the position bar, volume and balance (the title line shows the value while you drag,
  as in the player), Previous / Play / Pause / Stop / Next, Shuffle and Repeat.
- **Equalizer**: ON and AUTO, the curve of the current bands, and the preset menu; the menu shows the preset the
  sliders match.
- **Playlist**: the whole playlist with search; tap a track to play it (double-click on a computer). Below it, the
  number of tracks, their total time, Repeat and Shuffle.

The page updates the moment something changes in YarixAmp. While it is open it also gets a tiny ping every 2 seconds,
so a lost connection shows: if YarixAmp quits or the Wi-Fi drops, the time stops, the display shows pause and the
status reads **Reconnecting…** (a yellow dot on a phone) until YarixAmp is back.

## Settings

<img src="../images/remote-configure.png" width="400" alt="Remote's Configure window: port, the link with its QR code, access, access code and Tailscale">

| Setting | Choices | What it does |
|---|---|---|
| Port | 1024–65535, default 8095 | The port in the link. Change it if another program already uses 8095. |
| Link and QR code | — | The address to open on the phone; the QR code is the same link. |
| Access | Control / View only | View only shows what plays but ignores every button. |
| Access code | Keep the same / New on each start / No code | The code in the link. A new code on each start shuts out devices that had the old one. |
| Code | text, empty makes a new one | Your own code, or clear it for a fresh random one. |
| Allow Tailscale | off / on, default off | Your devices on Tailscale may connect too, from anywhere. |
| Open with Tailscale on | — | The Mac's Tailscale address and its QR code, or why there is none. |
| Match skin colors | on / off, default on | Adapts the web page palette to the active YarixAmp skin (`skin.colors`); turn off to keep the classic Winamp 2.91 look. |

## Away from home: Tailscale

The page normally answers only on your home network. To use it on mobile data or at another Wi-Fi, use
[Tailscale](https://tailscale.com), a free private network between your own devices:

1. Install Tailscale on the Mac and on the phone and sign in to the same account on both.
2. In **Configure**, turn on **Allow Tailscale**. The second link shows the Mac's Tailscale address
   (`http://100.x.y.z:8095/?code=…`) with its own QR code.
3. Open that link on the phone while Tailscale is on there. It works at home and away; the first visit with the code
   remembers the phone, as on the home network.

Only devices signed in to your Tailscale account can reach that address, and Tailscale encrypts the traffic between
them, so nothing is opened to the internet. Turning **Allow Tailscale** off disconnects those devices at once.

## Safety

- Only devices on the local network get an answer (private and link-local addresses), and with **Allow Tailscale** your
  devices on Tailscale; requests from the internet are refused.
- Without the code a device sees nothing. The code travels in the link once, then lives in a cookie for a year.
- The page opens only by an address or by a name your network gives the Mac (`.local`, `.ts.net`), so a website
  that points its own name at the Mac gets nothing, even with **No code**.
- At most 8 connections at once, small requests only, and a limit on commands per second.
- The plug-in runs as its own process: if it stops, YarixAmp keeps playing.
