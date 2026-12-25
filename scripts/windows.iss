#define Package "YarixAmp-" + ReleaseVersion + "-Windows-x86_64"

#define AudioTasks "mp3 or wav or flac or ogg or mp2 or m4a or aac or aif or aiff or opus or oga or au or snd or mid or midi or kar or rmi"
#define PlaylistTasks "m3u or m3u8 or pls or xspf or cue"
#define VideoTasks "mp4 or mov or m4v or mkv or avi or webm"
#define FormatTasks AudioTasks + " or " + PlaylistTasks + " or " + VideoTasks

[Setup]
AppId=com.deemoun.YarixAmp.desktop
AppName=YarixAmp
AppVersion={#ReleaseVersion}
VersionInfoVersion={#NumericVersion}
VersionInfoTextVersion={#ReleaseVersion}
VersionInfoProductTextVersion={#ReleaseVersion}
AppPublisher=Dmitry Yarygin
AppPublisherURL=https://github.com/deemoun/yarixamp
AppUpdatesURL=https://github.com/deemoun/yarixamp/releases
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\YarixAmp
DisableProgramGroupPage=yes
UninstallDisplayName=YarixAmp
UninstallDisplayIcon={app}\YarixAmp.ico
SetupIconFile=..\build\YarixAmp.ico
OutputDir=..\build
OutputBaseFilename={#Package}-Setup
WizardStyle=modern
RestartApplications=no
ChangesAssociations=yes
UsePreviousTasks=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
english.WizardSelectTasks=File types and shortcuts
english.SelectTasksDesc=Which files should list YarixAmp under Open with?
english.SelectTasksLabel2=Choose any formats or leave them all unchecked. You can choose a default player separately in Windows Settings.
russian.WizardSelectTasks=Форматы файлов и ярлыки
russian.SelectTasksDesc=Для каких файлов добавить YarixAmp в меню «Открыть с помощью»?
russian.SelectTasksLabel2=Отметьте нужные форматы или оставьте все флажки снятыми. Плеер по умолчанию выбирается отдельно в параметрах Windows.

[Tasks]
Name: "mp3"; Description: "MP3 (.mp3)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "wav"; Description: "WAV (.wav)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "flac"; Description: "FLAC (.flac)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "ogg"; Description: "OGG (.ogg)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "mp2"; Description: "MP2 (.mp2)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "m4a"; Description: "M4A ALAC or system AAC (.m4a)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "aac"; Description: "System AAC (.aac)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "aif"; Description: "AIF (.aif)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "aiff"; Description: "AIFF (.aiff)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "opus"; Description: "OPUS (.opus)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "oga"; Description: "OGA (.oga)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "au"; Description: "AU (.au)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "snd"; Description: "SND (.snd)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "mid"; Description: "MID (.mid)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "midi"; Description: "MIDI (.midi)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "kar"; Description: "KAR (.kar)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "rmi"; Description: "RMI (.rmi)"; GroupDescription: "{cm:AudioFormats}"; Flags: unchecked
Name: "m3u"; Description: "M3U (.m3u)"; GroupDescription: "{cm:PlaylistFormats}"; Flags: unchecked
Name: "m3u8"; Description: "M3U8 (.m3u8)"; GroupDescription: "{cm:PlaylistFormats}"; Flags: unchecked
Name: "pls"; Description: "PLS (.pls)"; GroupDescription: "{cm:PlaylistFormats}"; Flags: unchecked
Name: "xspf"; Description: "XSPF (.xspf)"; GroupDescription: "{cm:PlaylistFormats}"; Flags: unchecked
Name: "cue"; Description: "CUE (.cue)"; GroupDescription: "{cm:PlaylistFormats}"; Flags: unchecked
Name: "mp4"; Description: "MP4 video (.mp4)"; GroupDescription: "{cm:VideoFormats}"; Flags: unchecked
Name: "mov"; Description: "MOV video (.mov)"; GroupDescription: "{cm:VideoFormats}"; Flags: unchecked
Name: "m4v"; Description: "M4V video (.m4v)"; GroupDescription: "{cm:VideoFormats}"; Flags: unchecked
Name: "mkv"; Description: "MKV (.mkv)"; GroupDescription: "{cm:VideoFormats}"; Flags: unchecked
Name: "avi"; Description: "AVI (.avi)"; GroupDescription: "{cm:VideoFormats}"; Flags: unchecked
Name: "webm"; Description: "WebM VP8 (.webm)"; GroupDescription: "{cm:VideoFormats}"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\build\{#Package}.exe"; DestDir: "{app}"; DestName: "YarixAmp.exe"; Flags: ignoreversion
Source: "..\build\YarixAmp.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\build\Rust-notices.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\YarixAmp"; Filename: "{app}\YarixAmp.exe"; IconFilename: "{app}\YarixAmp.ico"; WorkingDir: "{app}"
Name: "{userdesktop}\YarixAmp"; Filename: "{app}\YarixAmp.exe"; IconFilename: "{app}\YarixAmp.ico"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "YarixAmp"; ValueData: "Software\YarixAmp\Capabilities"; Flags: uninsdeletevalue; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueName: "YarixAmp"; Flags: deletevalue uninsdeletevalue; Tasks: not ({#FormatTasks})
Root: HKCU; Subkey: "Software\YarixAmp"; Flags: uninsdeletekeyifempty; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "YarixAmp"; Flags: uninsdeletekey; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities"; Flags: deletekey uninsdeletekey; Tasks: not ({#FormatTasks})
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Play local audio, video and playlists with YarixAmp."; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\YarixAmp.ico,0"; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "YarixAmp"; Flags: uninsdeletekey; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe"; Flags: deletekey uninsdeletekey; Tasks: not ({#FormatTasks})
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\shell\open\command"; ValueType: string; ValueData: """{app}\YarixAmp.exe"" ""%1"""; Tasks: {#FormatTasks}

Root: HKCU; Subkey: "Software\Classes\YarixAmp.Audio"; ValueType: string; ValueData: "YarixAmp Audio"; Flags: uninsdeletekey; Tasks: {#AudioTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Audio"; Flags: deletekey uninsdeletekey; Tasks: not ({#AudioTasks})
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Audio\DefaultIcon"; ValueType: string; ValueData: "{app}\YarixAmp.ico,0"; Tasks: {#AudioTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Audio\shell\open\command"; ValueType: string; ValueData: """{app}\YarixAmp.exe"" ""%1"""; Tasks: {#AudioTasks}

Root: HKCU; Subkey: "Software\Classes\YarixAmp.Playlist"; ValueType: string; ValueData: "YarixAmp Playlist"; Flags: uninsdeletekey; Tasks: {#PlaylistTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Video"; ValueType: string; ValueData: "YarixAmp Video"; Flags: uninsdeletekey; Tasks: {#VideoTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Playlist"; Flags: deletekey uninsdeletekey; Tasks: not ({#PlaylistTasks})
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Video"; Flags: deletekey uninsdeletekey; Tasks: not ({#VideoTasks})
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Playlist\DefaultIcon"; ValueType: string; ValueData: "{app}\YarixAmp.ico,0"; Tasks: {#PlaylistTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Video\DefaultIcon"; ValueType: string; ValueData: "{app}\YarixAmp.ico,0"; Tasks: {#VideoTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Playlist\shell\open\command"; ValueType: string; ValueData: """{app}\YarixAmp.exe"" ""%1"""; Tasks: {#PlaylistTasks}
Root: HKCU; Subkey: "Software\Classes\YarixAmp.Video\shell\open\command"; ValueType: string; ValueData: """{app}\YarixAmp.exe"" ""%1"""; Tasks: {#VideoTasks}

; Rebuild only our format lists so an upgrade also removes unchecked formats.
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; Flags: deletekey; Tasks: {#FormatTasks}
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; Flags: deletekey; Tasks: {#FormatTasks}

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp3"; ValueData: "YarixAmp.Audio"; Tasks: mp3
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""; Tasks: mp3
Root: HKCU; Subkey: "Software\Classes\.mp3\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: mp3
Root: HKCU; Subkey: "Software\Classes\.mp3\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not mp3

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wav"; ValueData: "YarixAmp.Audio"; Tasks: wav
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""; Tasks: wav
Root: HKCU; Subkey: "Software\Classes\.wav\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: wav
Root: HKCU; Subkey: "Software\Classes\.wav\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not wav

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".flac"; ValueData: "YarixAmp.Audio"; Tasks: flac
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""; Tasks: flac
Root: HKCU; Subkey: "Software\Classes\.flac\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: flac
Root: HKCU; Subkey: "Software\Classes\.flac\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not flac

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ogg"; ValueData: "YarixAmp.Audio"; Tasks: ogg
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""; Tasks: ogg
Root: HKCU; Subkey: "Software\Classes\.ogg\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: ogg
Root: HKCU; Subkey: "Software\Classes\.ogg\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not ogg

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp2"; ValueData: "YarixAmp.Audio"; Tasks: mp2
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".mp2"; ValueData: ""; Tasks: mp2
Root: HKCU; Subkey: "Software\Classes\.mp2\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: mp2
Root: HKCU; Subkey: "Software\Classes\.mp2\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not mp2

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4a"; ValueData: "YarixAmp.Audio"; Tasks: m4a
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".aac"; ValueData: "YarixAmp.Audio"; Tasks: aac
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".m4a"; ValueData: ""; Tasks: m4a
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".aac"; ValueData: ""; Tasks: aac
Root: HKCU; Subkey: "Software\Classes\.m4a\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: m4a
Root: HKCU; Subkey: "Software\Classes\.aac\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: aac
Root: HKCU; Subkey: "Software\Classes\.m4a\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not m4a
Root: HKCU; Subkey: "Software\Classes\.aac\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not aac

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".aif"; ValueData: "YarixAmp.Audio"; Tasks: aif
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".aif"; ValueData: ""; Tasks: aif
Root: HKCU; Subkey: "Software\Classes\.aif\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: aif
Root: HKCU; Subkey: "Software\Classes\.aif\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not aif

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".aiff"; ValueData: "YarixAmp.Audio"; Tasks: aiff
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".aiff"; ValueData: ""; Tasks: aiff
Root: HKCU; Subkey: "Software\Classes\.aiff\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: aiff
Root: HKCU; Subkey: "Software\Classes\.aiff\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not aiff

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".opus"; ValueData: "YarixAmp.Audio"; Tasks: opus
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".opus"; ValueData: ""; Tasks: opus
Root: HKCU; Subkey: "Software\Classes\.opus\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: opus
Root: HKCU; Subkey: "Software\Classes\.opus\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not opus

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".oga"; ValueData: "YarixAmp.Audio"; Tasks: oga
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".oga"; ValueData: ""; Tasks: oga
Root: HKCU; Subkey: "Software\Classes\.oga\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: oga
Root: HKCU; Subkey: "Software\Classes\.oga\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not oga

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".au"; ValueData: "YarixAmp.Audio"; Tasks: au
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".au"; ValueData: ""; Tasks: au
Root: HKCU; Subkey: "Software\Classes\.au\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: au
Root: HKCU; Subkey: "Software\Classes\.au\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not au

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".snd"; ValueData: "YarixAmp.Audio"; Tasks: snd
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".snd"; ValueData: ""; Tasks: snd
Root: HKCU; Subkey: "Software\Classes\.snd\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: snd
Root: HKCU; Subkey: "Software\Classes\.snd\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not snd


Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mid"; ValueData: "YarixAmp.Audio"; Tasks: mid
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".mid"; ValueData: ""; Tasks: mid
Root: HKCU; Subkey: "Software\Classes\.mid\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: mid
Root: HKCU; Subkey: "Software\Classes\.mid\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not mid

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".midi"; ValueData: "YarixAmp.Audio"; Tasks: midi
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".midi"; ValueData: ""; Tasks: midi
Root: HKCU; Subkey: "Software\Classes\.midi\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: midi
Root: HKCU; Subkey: "Software\Classes\.midi\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not midi

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".kar"; ValueData: "YarixAmp.Audio"; Tasks: kar
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".kar"; ValueData: ""; Tasks: kar
Root: HKCU; Subkey: "Software\Classes\.kar\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: kar
Root: HKCU; Subkey: "Software\Classes\.kar\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not kar

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rmi"; ValueData: "YarixAmp.Audio"; Tasks: rmi
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".rmi"; ValueData: ""; Tasks: rmi
Root: HKCU; Subkey: "Software\Classes\.rmi\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Audio"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: rmi
Root: HKCU; Subkey: "Software\Classes\.rmi\OpenWithProgids"; ValueName: "YarixAmp.Audio"; Flags: deletevalue uninsdeletevalue; Tasks: not rmi

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m3u"; ValueData: "YarixAmp.Playlist"; Tasks: m3u
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".m3u"; ValueData: ""; Tasks: m3u
Root: HKCU; Subkey: "Software\Classes\.m3u\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Playlist"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: m3u
Root: HKCU; Subkey: "Software\Classes\.m3u\OpenWithProgids"; ValueName: "YarixAmp.Playlist"; Flags: deletevalue uninsdeletevalue; Tasks: not m3u

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m3u8"; ValueData: "YarixAmp.Playlist"; Tasks: m3u8
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".m3u8"; ValueData: ""; Tasks: m3u8
Root: HKCU; Subkey: "Software\Classes\.m3u8\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Playlist"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: m3u8
Root: HKCU; Subkey: "Software\Classes\.m3u8\OpenWithProgids"; ValueName: "YarixAmp.Playlist"; Flags: deletevalue uninsdeletevalue; Tasks: not m3u8

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pls"; ValueData: "YarixAmp.Playlist"; Tasks: pls
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".pls"; ValueData: ""; Tasks: pls
Root: HKCU; Subkey: "Software\Classes\.pls\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Playlist"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: pls
Root: HKCU; Subkey: "Software\Classes\.pls\OpenWithProgids"; ValueName: "YarixAmp.Playlist"; Flags: deletevalue uninsdeletevalue; Tasks: not pls

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xspf"; ValueData: "YarixAmp.Playlist"; Tasks: xspf
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".xspf"; ValueData: ""; Tasks: xspf
Root: HKCU; Subkey: "Software\Classes\.xspf\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Playlist"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: xspf
Root: HKCU; Subkey: "Software\Classes\.xspf\OpenWithProgids"; ValueName: "YarixAmp.Playlist"; Flags: deletevalue uninsdeletevalue; Tasks: not xspf

Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cue"; ValueData: "YarixAmp.Playlist"; Tasks: cue
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp4"; ValueData: "YarixAmp.Video"; Tasks: mp4
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mov"; ValueData: "YarixAmp.Video"; Tasks: mov
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4v"; ValueData: "YarixAmp.Video"; Tasks: m4v
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mkv"; ValueData: "YarixAmp.Video"; Tasks: mkv
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avi"; ValueData: "YarixAmp.Video"; Tasks: avi
Root: HKCU; Subkey: "Software\YarixAmp\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webm"; ValueData: "YarixAmp.Video"; Tasks: webm
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".cue"; ValueData: ""; Tasks: cue
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""; Tasks: mp4
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""; Tasks: mov
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".m4v"; ValueData: ""; Tasks: m4v
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""; Tasks: mkv
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""; Tasks: avi
Root: HKCU; Subkey: "Software\Classes\Applications\YarixAmp.exe\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""; Tasks: webm
Root: HKCU; Subkey: "Software\Classes\.cue\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Playlist"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: cue
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Video"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: mp4
Root: HKCU; Subkey: "Software\Classes\.mov\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Video"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: mov
Root: HKCU; Subkey: "Software\Classes\.m4v\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Video"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: m4v
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Video"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: mkv
Root: HKCU; Subkey: "Software\Classes\.avi\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Video"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: avi
Root: HKCU; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueType: string; ValueName: "YarixAmp.Video"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: webm
Root: HKCU; Subkey: "Software\Classes\.cue\OpenWithProgids"; ValueName: "YarixAmp.Playlist"; Flags: deletevalue uninsdeletevalue; Tasks: not cue
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueName: "YarixAmp.Video"; Flags: deletevalue uninsdeletevalue; Tasks: not mp4
Root: HKCU; Subkey: "Software\Classes\.mov\OpenWithProgids"; ValueName: "YarixAmp.Video"; Flags: deletevalue uninsdeletevalue; Tasks: not mov
Root: HKCU; Subkey: "Software\Classes\.m4v\OpenWithProgids"; ValueName: "YarixAmp.Video"; Flags: deletevalue uninsdeletevalue; Tasks: not m4v
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithProgids"; ValueName: "YarixAmp.Video"; Flags: deletevalue uninsdeletevalue; Tasks: not mkv
Root: HKCU; Subkey: "Software\Classes\.avi\OpenWithProgids"; ValueName: "YarixAmp.Video"; Flags: deletevalue uninsdeletevalue; Tasks: not avi
Root: HKCU; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueName: "YarixAmp.Video"; Flags: deletevalue uninsdeletevalue; Tasks: not webm

[CustomMessages]
AudioFormats=Audio files
PlaylistFormats=Playlists
VideoFormats=Video files
ChooseDefaults=Choose YarixAmp as the default player in Windows Settings
russian.AudioFormats=Аудиофайлы
russian.PlaylistFormats=Плейлисты
russian.VideoFormats=Видеофайлы
russian.ChooseDefaults=Выбрать YarixAmp плеером по умолчанию в параметрах Windows

[Run]
Filename: "ms-settings:defaultapps?registeredAppUser=YarixAmp"; Description: "{cm:ChooseDefaults}"; Tasks: {#FormatTasks}; MinVersion: 10.0.22000; Flags: shellexec postinstall unchecked skipifsilent nowait
Filename: "ms-settings:defaultapps"; Description: "{cm:ChooseDefaults}"; Tasks: {#FormatTasks}; OnlyBelowVersion: 10.0.22000; Flags: shellexec postinstall unchecked skipifsilent nowait
Filename: "{app}\YarixAmp.exe"; Description: "{cm:LaunchProgram,YarixAmp}"; Flags: nowait postinstall skipifsilent

[Code]
var
  FormatsLoaded: Boolean;

procedure RestoreFormat(Ext: String);
begin
  if RegValueExists(HKCU, 'Software\YarixAmp\Capabilities\FileAssociations', '.' + Ext) then
    WizardSelectTasks(Ext)
  else
    WizardSelectTasks('!' + Ext);
end;

procedure CurPageChanged(CurPageID: Integer);
var
  I: Integer;
begin
  if (CurPageID <> wpSelectTasks) or FormatsLoaded then
    Exit;
  FormatsLoaded := True;
  { Respect explicit installer choices. Otherwise use the player's current selections. }
  for I := 1 to ParamCount do
    if (Pos('/TASKS=', Uppercase(ParamStr(I))) = 1) or
       (Pos('/MERGETASKS=', Uppercase(ParamStr(I))) = 1) or
       (Pos('/LOADINF=', Uppercase(ParamStr(I))) = 1) then
      Exit;
  RestoreFormat('mp3');
  RestoreFormat('wav');
  RestoreFormat('flac');
  RestoreFormat('ogg');
  RestoreFormat('mp2');
  RestoreFormat('m4a');
  RestoreFormat('aac');
  RestoreFormat('aif');
  RestoreFormat('aiff');
  RestoreFormat('opus');
  RestoreFormat('oga');
  RestoreFormat('au');
  RestoreFormat('snd');
  RestoreFormat('mid');
  RestoreFormat('midi');
  RestoreFormat('kar');
  RestoreFormat('rmi');
  RestoreFormat('m3u');
  RestoreFormat('m3u8');
  RestoreFormat('pls');
  RestoreFormat('xspf');
  RestoreFormat('cue');
  RestoreFormat('mp4');
  RestoreFormat('mov');
  RestoreFormat('m4v');
  RestoreFormat('mkv');
  RestoreFormat('avi');
  RestoreFormat('webm');
end;
