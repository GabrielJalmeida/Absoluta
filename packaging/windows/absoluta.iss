; Absoluta 0.1.0 Pre-alpha: per-user installer from a verified package.
; Both build variants deliberately share an AppId and cannot coexist in
; one user's installation. The portable archives can coexist separately.
#ifndef PayloadDir
  #error PayloadDir must be provided
#endif
#ifndef OutputDir
  #error OutputDir must be provided
#endif
#ifndef BuildMode
  #error BuildMode must be provided
#endif
#if BuildMode == "experimental"
  #define ModeLabel "Experimental real files and AI"
#elif BuildMode == "standard"
  #define ModeLabel "Standard"
#else
  #error Unknown BuildMode
#endif
#define AppVersion "0.1.0"

[Setup]
AppId={{1D56CB7D-CC74-46ED-9441-3D4AAA493B39}
AppName=Absoluta
AppVersion={#AppVersion}
AppVerName=Absoluta {#AppVersion} Pre-alpha ({#ModeLabel})
AppPublisher=Gabriel Jose de Almeida
AppPublisherURL=https://absoluta-manual.vercel.app/
AppSupportURL=https://github.com/GabrielJalmeida/Absoluta
DefaultDirName={localappdata}\Programs\Absoluta
DefaultGroupName=Absoluta
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesEnvironment=yes
ChangesAssociations=yes
CloseApplications=no
RestartApplications=no
WizardStyle=modern
SetupIconFile=..\..\crates\absoluta-cli\assets\absoluta.ico
UninstallDisplayIcon={app}\absoluta.exe
OutputDir={#OutputDir}
OutputBaseFilename=absoluta-{#AppVersion}-windows-x86_64-{#BuildMode}-setup
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
english.AddPath=Add Absoluta to my user PATH (new terminals)
brazilianportuguese.AddPath=Adicionar Absoluta ao PATH do usuario (novos terminais)
english.Associate=Register .abs source files for Open with (Notepad; never execute scripts)
brazilianportuguese.Associate=Registrar arquivos .abs em Abrir com (Bloco de Notas; sem executar scripts)
english.VSCode=Install Absoluta file recognition and icons in Visual Studio Code
brazilianportuguese.VSCode=Instalar reconhecimento de arquivos e icones no Visual Studio Code
english.VSCodeFailed=VS Code extension installation did not complete. Install the bundled VSIX from VS Code:
brazilianportuguese.VSCodeFailed=Não foi possível instalar a extensão do VS Code. Instale o VSIX incluído pelo VS Code:
english.Manual=Absoluta language manual
brazilianportuguese.Manual=Manual da linguagem Absoluta

[Tasks]
Name: "addtopath"; Description: "{cm:AddPath}"
Name: "associate"; Description: "{cm:Associate}"
Name: "vscode"; Description: "{cm:VSCode}"; Check: VSCodeAvailable

[Files]
Source: "{#PayloadDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs


[Icons]
Name: "{group}\{cm:Manual}"; Filename: "{app}\ABSOLUTA_MANUAL.html"; IconFilename: "{app}\absoluta.exe"
Name: "{group}\Uninstall Absoluta"; Filename: "{uninstallexe}"

[Registry]
Root: HKCU; Subkey: "Software\Absoluta\Installer"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Absoluta\Installer"; ValueType: string; ValueName: "Mode"; ValueData: "{#BuildMode}"; Flags: uninsdeletevalue uninsdeletekeyifempty
; Do not set the default .abs handler or change the Windows UserChoice.
Root: HKCU; Subkey: "Software\Classes\Absoluta.Source"; ValueType: string; ValueData: "Absoluta source file"; Flags: uninsdeletekey; Tasks: associate
Root: HKCU; Subkey: "Software\Classes\Absoluta.Source\DefaultIcon"; ValueType: string; ValueData: "{app}\absoluta-file.ico,0"; Tasks: associate
Root: HKCU; Subkey: "Software\Classes\Absoluta.Source\shell\open\command"; ValueType: string; ValueData: """{sys}\notepad.exe"" ""%1"""; Tasks: associate
Root: HKCU; Subkey: "Software\Classes\.abs\OpenWithProgids"; ValueType: string; ValueName: "Absoluta.Source"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate

[Code]
const
  StateKey = 'Software\Absoluta\Installer';
  EnvKey = 'Environment';

function CleanPathPart(Value: String): String;
begin
  Result := Trim(Value);
  if (Length(Result) >= 2) and (Result[1] = '"') and
     (Result[Length(Result)] = '"') then
    Result := Copy(Result, 2, Length(Result) - 2);
  Result := RemoveBackslashUnlessRoot(Result);
end;

function HasPathPart(const Value, Directory: String): Boolean;
var
  Rest, Part: String;
  P: Integer;
begin
  Result := False;
  Rest := Value;
  repeat
    P := Pos(';', Rest);
    if P = 0 then Part := Rest
    else Part := Copy(Rest, 1, P - 1);
    if CompareText(CleanPathPart(Part), CleanPathPart(Directory)) = 0 then
    begin
      Result := True;
      exit;
    end;
    if P > 0 then Delete(Rest, 1, P);
  until P = 0;
end;

{ Remove exactly one last matching entry, preserving every unrelated entry.
  The ownership marker is written only if this installer added the entry. }
function RemoveLastPart(const Value, Directory: String): String;
var
  I, First, LastStart, LastEnd: Integer;
  Part, Scan: String;
begin
  Scan := Value + ';';
  First := 1;
  LastStart := 0;
  LastEnd := 0;
  for I := 1 to Length(Scan) do
  begin
    if Scan[I] = ';' then
    begin
      Part := Copy(Value, First, I - First);
      if CompareText(CleanPathPart(Part), CleanPathPart(Directory)) = 0 then
      begin
        LastStart := First;
        LastEnd := I - 1;
      end;
      First := I + 1;
    end;
  end;
  Result := Value;
  if LastStart > 0 then
  begin
    if LastStart > 1 then LastStart := LastStart - 1
    else if LastEnd < Length(Value) then LastEnd := LastEnd + 1;
    Delete(Result, LastStart, LastEnd - LastStart + 1);
  end;
end;

function ReadUserPath(var Value: String): Boolean;
begin
  Value := '';
  Result := RegQueryStringValue(HKCU, EnvKey, 'Path', Value);
  if not Result then Result := not RegValueExists(HKCU, EnvKey, 'Path');
end;

function FolderHasContents(const Directory: String): Boolean;
var
  Item: TFindRec;
begin
  Result := False;
  if FindFirst(AddBackslash(Directory) + '*', Item) then
  try
    repeat
      if (Item.Name <> '.') and (Item.Name <> '..') then
      begin
        Result := True;
        exit;
      end;
    until not FindNext(Item);
  finally
    FindClose(Item);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Directory, Previous, Value: String;
begin
  Result := '';
  Directory := ExpandConstant('{app}');
  if (Pos(';', Directory) > 0) or (Pos('%', Directory) > 0) or
     (Pos('"', Directory) > 0) then
    Result := 'Choose a folder without semicolon, percent or quote characters.';
  if RegQueryStringValue(HKCU, StateKey, 'InstallDir', Previous) then
  begin
    if CompareText(CleanPathPart(Previous), CleanPathPart(Directory)) <> 0 then
      Result := 'Uninstall the previous Absoluta installation before choosing another folder.';
  end
  else if FolderHasContents(Directory) then
    Result := 'Choose an empty folder for a new Absoluta installation.';
  if WizardIsTaskSelected('addtopath') then
  begin
    if not ReadUserPath(Value) then
      Result := 'Cannot safely read the user PATH. Uncheck the PATH option to continue.'
    else if Length(Value) + Length(Directory) + 1 > 30000 then
      Result := 'User PATH is too long. Uncheck the PATH option to continue.';
  end;
end;

procedure RemoveOwnedPath;
var
  Directory, Value, Updated: String;
begin
  if not RegQueryStringValue(HKCU, StateKey, 'ManagedPath', Directory) then exit;
  if not ReadUserPath(Value) then
  begin
    Log('User PATH could not be read; leaving it untouched.');
    exit;
  end;
  Updated := RemoveLastPart(Value, Directory);
  if (Updated <> Value) and
     not RegWriteStringValue(HKCU, EnvKey, 'Path', Updated) then
  begin
    Log('User PATH could not be updated; leaving ownership marker.');
    exit;
  end;
  RegDeleteValue(HKCU, StateKey, 'ManagedPath');
end;

{ Only use the standard stable VS Code installation locations, not PATH.
  No editor/theme/default-handler settings are changed by this installer. }
function VSCodeCLI: String;
begin
  Result := ExpandConstant('{localappdata}\Programs\Microsoft VS Code\bin\code.cmd');
  if FileExists(Result) then exit;
  Result := ExpandConstant('{commonpf64}\Microsoft VS Code\bin\code.cmd');
  if FileExists(Result) then exit;
  Result := ExpandConstant('{commonpf32}\Microsoft VS Code\bin\code.cmd');
  if not FileExists(Result) then Result := '';
end;

function VSCodeAvailable: Boolean;
begin
  Result := (VSCodeCLI <> '') and not WizardSilent;
end;

procedure InstallEditorSupport;
var
  CLI, PackageFile, Params: String;
  ResultCode: Integer;
  Installed: Boolean;
begin
  if WizardSilent or not WizardIsTaskSelected('vscode') then exit;
  CLI := VSCodeCLI;
  PackageFile := ExpandConstant('{app}\absoluta-language.vsix');
  { cmd parameter expansion must not interpret a percent sign in either path. }
  Installed := False;
  if (CLI <> '') and (Pos('%', CLI) = 0) and (Pos('%', PackageFile) = 0) then
  begin
    Params := '/D /V:OFF /S /C ""' + CLI + '" --install-extension "' + PackageFile + '""';
    if Exec(ExpandConstant('{cmd}'), Params, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
      Installed := ResultCode = 0;
  end;
  if not Installed then
  begin
    Log('VS Code extension not installed; local VSIX remains available.');
    MsgBox(CustomMessage('VSCodeFailed') + ' ' + PackageFile, mbInformation, MB_OK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Directory, Value, Updated: String;
begin
  if CurStep <> ssPostInstall then exit;
  InstallEditorSupport;
  if not WizardIsTaskSelected('addtopath') then
  begin
    RemoveOwnedPath;
    exit;
  end;
  Directory := ExpandConstant('{app}');
  if not ReadUserPath(Value) then
    RaiseException('Unable to safely read the user PATH.');
  if HasPathPart(Value, Directory) then exit;
  if Value = '' then Updated := Directory
  else Updated := Value + ';' + Directory;
  { RegWriteStringValue preserves an existing REG_EXPAND_SZ type. }
  if not RegWriteStringValue(HKCU, StateKey, 'ManagedPath', Directory) then
    RaiseException('Unable to record PATH ownership.');
  if not RegWriteStringValue(HKCU, EnvKey, 'Path', Updated) then
  begin
    RegDeleteValue(HKCU, StateKey, 'ManagedPath');
    RaiseException('Unable to add Absoluta to the user PATH.');
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then RemoveOwnedPath;
end;
