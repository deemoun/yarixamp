# Modules (in_mod)

**libopenmpt 0.8.10** (BSD) · input plug-in · needs YarixAmp 0.12

build: `scripts/build_mod_plugin.sh`

Tracker music from the Amiga and PC demoscene: MOD, XM, S3M, IT, MPTM, MTM, 669, STM, ULT, MED, OKT, FAR, AMF, DMF,
PSM and UMX.

## Desktop installation

Choose **YarixAmp → Plug-ins… → Install…**, select the extracted package
and click **Enable**. Open a tracker file to see its title, artist and length before playback. The player renders a temporary WAV when you play the module.
The renderer runs offline. Folder scans pick up enabled extensions.

## Fallback client

A module is rendered once, in a fraction of a second, and plays with the equalizer and visualizer. Length, title and
author show in the playlist as soon as the file is added. No settings.

### Install

Unzip and open `YarixAmp Modules.macampplugin`. The formats work right away.

To open them from Finder with a double-click, tick them in **Preferences ▸ Setup ▸ File types** (YarixAmp 0.16 and
newer); they are listed there while the plug-in is installed and go back to their old app when it is removed.
