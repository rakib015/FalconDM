#define MyAppName "FalconDM"
#define MyAppVersion "3.2.0"
#define MyAppPublisher "FalconDM Community"
#define MyAppURL "https://github.com/rakib015/FalconDM"
#define MyAppExeName "FalconDM.exe"

[Setup]
AppId={{D37D6E91-829C-4A23-8B3B-8C4529F4D1E8}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=dist_installer
OutputBaseFilename=FalconDM-Setup-v{#MyAppVersion}
SetupIconFile=assets\icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "Launch FalconDM automatically on Windows startup"; GroupDescription: "Windows Integration:"
Name: "torrentassoc"; Description: "Associate magnet: links and .torrent files with FalconDM"; GroupDescription: "Windows Integration:"; Flags: checkedonce
Name: "browserintegration"; Description: "Register browser integration (Chrome, Edge, Firefox, Brave, Opera)"; GroupDescription: "Browser Integration:"; Flags: checkedonce

[Files]
Source: "src-tauri\target\release\falcondm.exe"; DestDir: "{app}"; DestName: "FalconDM.exe"; Flags: ignoreversion
Source: "src-tauri\target\release\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "bin\yt-dlp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "bin\ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "bin\aria2c.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "browser_extension\*"; DestDir: "{app}\browser_extension"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "install_extension.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "install_extension.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "register_native_host.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autoprograms}\{#MyAppName}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autoprograms}\{#MyAppName}\Setup Browser Extension"; Filename: "{app}\install_extension.bat"; IconFilename: "{app}\assets\icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Windows Startup (Run key)
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: """{app}\{#MyAppExeName}"" --tray"; Tasks: autostart; Flags: uninsdeletevalue

; Chrome / Edge / Brave / Opera / Firefox Native Messaging Hosts (uninsdeletekey on uninstall)
Root: HKCU; Subkey: "Software\Google\Chrome\NativeMessagingHosts\com.falcondm.downloader"; ValueType: string; ValueData: "{userappdata}\FalconDM\native_messaging\com.falcondm.downloader.json"; Tasks: browserintegration; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Edge\NativeMessagingHosts\com.falcondm.downloader"; ValueType: string; ValueData: "{userappdata}\FalconDM\native_messaging\com.falcondm.downloader.json"; Tasks: browserintegration; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.falcondm.downloader"; ValueType: string; ValueData: "{userappdata}\FalconDM\native_messaging\com.falcondm.downloader.json"; Tasks: browserintegration; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Mozilla\NativeMessagingHosts\com.falcondm.downloader"; ValueType: string; ValueData: "{userappdata}\FalconDM\native_messaging\com.falcondm.downloader_firefox.json"; Tasks: browserintegration; Flags: uninsdeletekey

; Magnet links & .torrent file associations (HKCU)
Root: HKCU; Subkey: "Software\Classes\magnet"; ValueType: string; ValueData: "URL:Magnet Protocol"; Tasks: torrentassoc; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\magnet"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: torrentassoc; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\magnet\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: torrentassoc; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.torrent"; ValueType: string; ValueData: "FalconDM.Torrent"; Tasks: torrentassoc; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\FalconDM.Torrent"; ValueType: string; ValueData: "BitTorrent File"; Tasks: torrentassoc; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\FalconDM.Torrent\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: torrentassoc; Flags: uninsdeletekey

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command ""$k='Microsoft\EdgeUpdate\Clients\{{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}}'; if (-not (Test-Path ""HKLM:\SOFTWARE\WOW6432Node\$k"") -and -not (Test-Path ""HKLM:\SOFTWARE\$k"") -and -not (Test-Path ""HKCU:\SOFTWARE\$k"")) {{ $p=Join-Path $env:TEMP 'MicrosoftEdgeWebview2Setup.exe'; Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $p -UseBasicParsing; Start-Process $p -ArgumentList '/silent','/install' -Wait; Remove-Item $p -Force -ErrorAction SilentlyContinue }}"""; Flags: runhidden
Filename: "{app}\register_native_host.bat"; Flags: runhidden; Tasks: browserintegration
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\install_extension.bat"; Description: "Open Browser Extension Setup (Chrome, Edge, Brave, Opera, Firefox)"; Flags: postinstall skipifsilent unchecked

