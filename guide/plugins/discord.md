# Discord Now Playing (gen_discord)

**Version 1.0** · General Purpose plug-in · talks to the Discord app on this Mac ·
[source](../../plugins/gen_discord/)

Your Discord profile shows what YarixAmp plays: "Listening to YarixAmp", the title, the artist and the time, with a bar to
the end of the track. Friends see it next to your name.

## Turning it on

Install the plug-in and turn it on in **YarixAmp → Plug-ins…** and choose **Allow Network Once…**. The Discord app must be running on
the same Mac, and its **User Settings ▸ Activity Privacy ▸ Share my activity** must be on.

## How it behaves

- The status shows only while music plays; pause or stop clears it, and so does turning the plug-in off or quitting
  YarixAmp.
- A radio station shows the song it announces and the time since you tuned in.
- It waits about a second after a change, so skipping through the playlist sends Discord one update.
- Use **Revoke Network** to disconnect the plug-in.
- Without Discord the plug-in does nothing; start Discord later and the next track shows up there.
- It only sends the title, artist, album and time to the Discord app on this Mac; nothing comes back from Discord.
- No settings: to stop sharing, turn the plug-in off.
