# Sleep Timer (gen_sleep)

**Version 1.3** · General Purpose plug-in · needs YarixAmp 0.13 · no network ·
[source](../../plugins/gen_sleep/)

Falls asleep with you: after the chosen time, or at the end of the current track, YarixAmp stops with a fadeout, stops
or pauses.

## Turning it on

Use **YarixAmp → Plug-ins… → Install…** and enable Sleep Timer. Choose
**Show** to open its custom window or select a setting and click **Configure…**.

## The window

<img src="../images/sleep-timer-window.png" width="550" alt="Sleep Timer countdown, timer keys and action buttons">

The display shows the minutes left or END OF TRACK. Use the upper keys to set
the time and the lower keys to choose the action. The window follows player
scale. Reopen it from **Plug-ins** after restarting the app.

## Settings

<img src="../images/sleep-timer-configure.png" width="400" alt="Sleep Timer Configure window: timer and action">

| Setting | Choices | Default |
|---|---|---|
| Timer | Off, 15, 30, 45, 60, 90, 120 minutes, At end of current track | Off |
| Action | Stop with fadeout / Stop / Pause | Stop with fadeout |

- Picking a time starts the countdown from that moment; picking another starts it again, **Off** cancels it.
- **At end of current track** turns on YarixAmp's own Stop after current, so playback simply stops when the track ends.
- Once the timer fires it turns itself back to **Off**; it is also **Off** after YarixAmp restarts, so it never stops
  the next evening's music.
