# Sleep Timer (gen_sleep)

**Version 1.3** · General Purpose plug-in · needs YarixAmp 0.13 · no network ·
[source](../../plugins/gen_sleep/)

Falls asleep with you: after the chosen time, or at the end of the current track, YarixAmp stops with a fadeout, stops
or pauses.

## Turning it on

Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose ▸ Configure** (**Enable YarixAmp Sleep
Timer**). The status line there shows what is set, for example `Sleep timer: 30 min`, and **Show Log** what the
plug-in did.

## The window

<img src="../images/sleep-timer-window.png" width="550" alt="Sleep Timer window: the minutes left, the timer keys and what happens at the end">

A small window of its own (YarixAmp 0.16 and later) to keep next to the player, so setting the timer for the night is
one click. Once the plug-in is on, open it from the main menu, with the other plug-in windows (like Lyrics): the display shows the minutes left (or END OF TRACK), the top keys set the time, the bottom ones what
happens when it runs out. It sticks to the player's windows, follows Double Size, and opens again next time if you
leave it open. Older YarixAmp versions show the same settings in the Configure dialog below. From YarixAmp 0.17 (plug-in 1.2) its title bar dims while another window is in front, as the player's do, and it stays sharp at Double Size.

## Settings (YarixAmp 0.13–0.15)

<img src="../images/sleep-timer-configure.png" width="400" alt="Sleep Timer Configure window: timer and action">

| Setting | Choices | Default |
|---|---|---|
| Timer | Off, 15, 30, 45, 60, 90, 120 minutes, At end of current track | Off |
| Action | Stop with fadeout / Stop / Pause | Stop with fadeout |

- Picking a time starts the countdown from that moment; picking another starts it again, **Off** cancels it.
- **At end of current track** turns on YarixAmp's own Stop after current, so playback simply stops when the track ends.
- Once the timer fires it turns itself back to **Off**; it is also **Off** after YarixAmp restarts, so it never stops
  the next evening's music.
