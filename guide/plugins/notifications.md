# Notifications (gen_notify)

**Version 1.0** · General Purpose plug-in · needs YarixAmp 0.14 · no network ·
[source](../../plugins/gen_notify/)

A macOS notification with the title and artist when a new track starts, and when an internet radio station moves to
the next song.

<p align="center"><img src="../images/notification.png" width="376" alt="A YarixAmp notification: the new track's title and artist with the YarixAmp icon"></p>

## Turning it on

Use **YarixAmp → Plug-ins… → Install…**, choose Notifications and click **Enable**. The first notification makes
macOS ask whether YarixAmp may show notifications; allow it. Their style (banner, sound, Notification Centre) is set in
**System Settings ▸ Notifications ▸ YarixAmp**.

## How it behaves

- It waits about a second after a change, so skipping through the playlist doesn't fire a notification per track.
- A track without tags shows its file or stream name.
- No settings: to stop the notifications, turn the plug-in off.
