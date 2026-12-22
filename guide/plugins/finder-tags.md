# Finder Tags (gen_finder_tags)

**Version 1.0** · General Purpose plug-in · needs YarixAmp 0.20 · no network ·
[source](../../plugins/gen_finder_tags/)

Puts Finder's colour tags (Red, Orange, Yellow, Green, Blue, Purple, Gray) and tags of your own on files right from the
playlist, so you don't have to find each file in Finder. Winamp 2.95 had nothing like it, so it is an optional plug-in.

<p align="center"><img src="../images/finder-tags-window.png" width="275" alt="Finder Tags window for two selected playlist files: Red on both, Green, Blue and Road trip on one of them, each colour with its dot; a text field and Add on top, 2 files at the bottom"></p>

## Turning it on

Install the plug-in and turn it on in **Preferences ▸ Plug-ins ▸ General Purpose**. The playlist's item menu (right-click
an entry) gets **Finder Tags...** at the bottom.

## Tagging files

1. Select entries in the playlist, right-click one of them and choose **Finder Tags...**.
2. The window lists the colour tags under the names your Finder shows, each with its colour dot, then the other tags
   the files already have:
   `[x]` every selected file has the tag, `[-]` some do, `[  ]` none.
3. Click a tag to put it on every selected file; click a `[x]` tag to take it off them all.
4. To add a tag of your own, type its name in the field at the top and press **Add** or Return.

While the window is open it follows the playlist: click another entry, or select several, and it shows their tags.
A tag changed in Finder shows up at once too. The tags are written at once, the way Finder writes them, and Finder shows them with their colours. Other tags on the
files stay as they were. Radio streams and Subsonic or media server tracks aren't files on this Mac and are left out.
A file that can't be changed (read-only, on a locked disk) shows "Could not tag" and the reason.

## Settings

None.
