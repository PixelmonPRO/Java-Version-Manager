#ifndef ProductId
  #define ProductId "PixelmonPRO.JavaVersionManager.2"
  #define LinkTitle "Java Version Manager"
  #define StartLinks "{userprograms}"
  #define DesktopLinks "{userdesktop}"
#else
  #define LinkTitle ProductId
  #define StartLinks "{app}\Start"
  #define DesktopLinks "{app}\Desktop"
#endif

[Setup]
AppId={#ProductId}
SetupMutex={#ProductId}.Setup
AppName=Java Version Manager
AppVersion={#ProductVersion}
AppPublisher=Articuno
AppPublisherURL=https://github.com/PixelmonPRO/Java-Version-Manager
AppSupportURL=https://github.com/PixelmonPRO/Java-Version-Manager/issues
VersionInfoProductName=Java Version Manager
VersionInfoDescription=Java Version Manager Setup
VersionInfoProductTextVersion={#ProductVersion}
VersionInfoVersion={#FileVersion}
AppCopyright=Copyright 2026 Articuno
DefaultDirName={localappdata}\Programs\Java Version Manager
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\crates\app\assets\java-manager.ico
UninstallDisplayIcon={app}\java-manager.exe
OutputDir={#BuildOutput}
OutputBaseFilename=Java-Version-Manager-{#ProductVersion}-setup-x64
Compression=lzma2
SolidCompression=yes
RestartApplications=no
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
AlwaysShowDirOnReadyPage=yes
UsePreviousTasks=yes
WizardStyle=modern dynamic
WizardSizePercent=110,110
WizardImageFile={#Art}\welcome.bmp
WizardImageFileDynamicDark={#Art}\welcome.bmp
WizardSmallImageFile={#Art}\badge.bmp
WizardSmallImageFileDynamicDark={#Art}\badge-dark.bmp
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
en.WelcomeLabel1=Install Java Version Manager
ru.WelcomeLabel1=Установка Java Version Manager
en.WelcomeLabel2=Choose a JDK for each project and see which Java your terminal uses.%n%nSetup installs the app and command-line tools for your Windows account. It keeps your Java installations, JAVA_HOME and PATH unchanged.
ru.WelcomeLabel2=Выбирайте JDK для каждого проекта и проверяйте, какую Java запускает терминал.%n%nМастер установит приложение и консольные команды для вашей учётной записи Windows. Установленные версии Java, JAVA_HOME и PATH останутся без изменений.
en.SelectDirBrowseLabel=Choose an empty folder for a new installation.%nKeep the current folder to update or repair the app.
ru.SelectDirBrowseLabel=Для первой установки выберите пустую папку.%nДля обновления или восстановления оставьте текущую.
en.WizardSelectTasks=Shortcuts
ru.WizardSelectTasks=Ярлыки
en.SelectTasksDesc=How would you like to open Java Version Manager?
ru.SelectTasksDesc=Как вы хотите запускать Java Version Manager?
en.SelectTasksLabel2=Choose shortcuts for your Windows account. The console shortcut opens a command prompt in the program folder. It does not edit PATH.
ru.SelectTasksLabel2=Выберите ярлыки для своей учётной записи. Ярлык консоли открывает командную строку в папке программы. Переменная PATH не изменится.
en.FinishedLabel=Java Version Manager is ready. Open the app to find Java installations or read the quick start before selecting a default JDK.
ru.FinishedLabel=Java Version Manager готов к работе. Откройте приложение для поиска Java или прочитайте памятку перед выбором основной JDK.
en.ConfirmUninstall=Remove Java Version Manager? Your Java installations, settings and environment variables will be kept.
ru.ConfirmUninstall=Удалить Java Version Manager? Установленные JDK и JRE, настройки и переменные окружения сохранятся.

[CustomMessages]
en.StartLink=Add the app to the Start menu
ru.StartLink=Добавить приложение в меню «Пуск»
en.DesktopLink=Create a desktop shortcut
ru.DesktopLink=Создать ярлык на рабочем столе
en.ConsoleLink=Add a command prompt for set-java to the Start menu
ru.ConsoleLink=Добавить консоль для set-java в меню «Пуск»
en.Launch=Open Java Version Manager
ru.Launch=Открыть Java Version Manager
en.ReadGuide=Read the quick start
ru.ReadGuide=Открыть памятку по первому запуску
en.Guide=START-EN.txt
ru.Guide=START-RU.txt
en.NewFolder=Choose an empty folder for Java Version Manager. Do not use a JDK folder or a portable installation.
ru.NewFolder=Выберите пустую папку для Java Version Manager. Не указывайте папку JDK или переносимой версии.
en.SameFolder=To update the existing copy, use its current folder: %1
ru.SameFolder=Для обновления выберите папку установленной копии: %1
en.Update=Update Java Version Manager
ru.Update=Обновление Java Version Manager
en.Repair=Repair Java Version Manager
ru.Repair=Восстановление Java Version Manager
en.Keep=Installed version: %1%nSetup version: %2%n%nSetup will replace program files and let you review shortcuts. Your settings, JDKs, project files and environment variables will be kept.
ru.Keep=Установлено: %1%nВерсия установщика: %2%n%nМастер заменит файлы приложения и предложит проверить ярлыки. Настройки, JDK, файлы проектов и переменные окружения сохранятся.
en.Newer=A newer version is installed. Use its installer to repair the application.
ru.Newer=Установлена более новая версия. Для восстановления используйте её установщик.

[Tasks]
Name: "startmenu"; Description: "{cm:StartLink}"; GroupDescription: "Java Version Manager"
Name: "desktop"; Description: "{cm:DesktopLink}"; GroupDescription: "Java Version Manager"; Flags: unchecked
Name: "console"; Description: "{cm:ConsoleLink}"; GroupDescription: "set-java"; Flags: unchecked

[Files]
Source: "{#Portable}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{#StartLinks}\{#LinkTitle}"; Filename: "{app}\java-manager.exe"; WorkingDir: "{app}"; Tasks: startmenu
Name: "{#DesktopLinks}\{#LinkTitle}"; Filename: "{app}\java-manager.exe"; WorkingDir: "{app}"; Tasks: desktop
Name: "{#StartLinks}\{#LinkTitle} CLI"; Filename: "{cmd}"; Parameters: "/D /K .\set-java.exe --help"; WorkingDir: "{app}"; IconFilename: "{app}\set-java.exe"; Tasks: console

[Run]
Filename: "{app}\java-manager.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{cm:Guide}"; Description: "{cm:ReadGuide}"; Flags: shellexec nowait postinstall skipifsilent unchecked

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#ProductId}_is1';

var
  InstalledDir, InstalledVersion: String;

function VersionParts(Version: String; var Number: Int64; var Candidate: Integer): Boolean;
var
  Separator: Integer;
begin
  Separator := Pos('-rc.', Version);
  Candidate := 0;
  if Separator > 0 then
  begin
    Candidate := StrToIntDef(Copy(Version, Separator + 4, Length(Version)), -1);
    Version := Copy(Version, 1, Separator - 1);
  end;
  Result := (Candidate >= 0) and StrToVersion(Version, Number);
end;

function IsDowngrade: Boolean;
var
  Previous, Incoming: Int64;
  OldRC, NewRC: Integer;
begin
  Result := True;
  if not VersionParts(InstalledVersion, Previous, OldRC) then Exit;
  if not VersionParts('{#ProductVersion}', Incoming, NewRC) then Exit;
  Result := (Previous > Incoming) or
    ((Previous = Incoming) and (NewRC > 0) and ((OldRC = 0) or (OldRC > NewRC)));
end;

function InitializeSetup: Boolean;
begin
  Result := True;
  if RegQueryStringValue(HKCU, UninstallKey, 'InstallLocation', InstalledDir) then
  begin
    RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', InstalledVersion);
    if IsDowngrade then
    begin
      SuppressibleMsgBox(CustomMessage('Newer'), mbError, MB_OK, IDOK);
      Result := False;
    end;
  end;
end;

procedure InitializeWizard;
begin
  if InstalledDir <> '' then
  begin
    if InstalledVersion = '{#ProductVersion}' then
      WizardForm.WelcomeLabel1.Caption := CustomMessage('Repair')
    else
      WizardForm.WelcomeLabel1.Caption := CustomMessage('Update');
    WizardForm.WelcomeLabel2.Caption := FmtMessage(CustomMessage('Keep'), [InstalledVersion, '{#ProductVersion}']);
  end;
end;

function CheckDestination: String;
var
  Item: TFindRec;
begin
  Result := '';
  if InstalledDir <> '' then
  begin
    if CompareText(RemoveBackslashUnlessRoot(InstalledDir), RemoveBackslashUnlessRoot(WizardDirValue)) <> 0 then
      Result := FmtMessage(CustomMessage('SameFolder'), [InstalledDir]);
  end
  else if FindFirst(AddBackslash(WizardDirValue) + '*', Item) then
  begin
    try
      repeat
        if (Item.Name <> '.') and (Item.Name <> '..') then
        begin
          Result := CustomMessage('NewFolder');
          Break;
        end;
      until not FindNext(Item);
    finally
      FindClose(Item);
    end;
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Problem: String;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and not WizardSilent then
  begin
    Problem := CheckDestination;
    Result := Problem = '';
    if not Result then MsgBox(Problem, mbError, MB_OK);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := CheckDestination;
end;

procedure RetireShortcut(Task, LinkPath, Target, Arguments: String);
var
  Shell, Link: Variant;
begin
  if WizardIsTaskSelected(Task) or not FileExists(LinkPath) then Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Link := Shell.CreateShortcut(LinkPath);
    if (CompareText(Link.TargetPath, Target) = 0) and
       (CompareText(Link.WorkingDirectory, ExpandConstant('{app}')) = 0) and
       (Link.Arguments = Arguments) then
      DeleteFile(LinkPath);
  except
    Log('Shortcut ownership could not be verified. Leaving it in place.');
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and (InstalledDir <> '') then
  begin
    RetireShortcut('startmenu', ExpandConstant('{#StartLinks}\{#LinkTitle}.lnk'), ExpandConstant('{app}\java-manager.exe'), '');
    RetireShortcut('desktop', ExpandConstant('{#DesktopLinks}\{#LinkTitle}.lnk'), ExpandConstant('{app}\java-manager.exe'), '');
    RetireShortcut('console', ExpandConstant('{#StartLinks}\{#LinkTitle} CLI.lnk'), ExpandConstant('{cmd}'), '/D /K .\set-java.exe --help');
  end;
end;
