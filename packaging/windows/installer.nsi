Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

Var IsUpdate
Var WelcomeText

Name "PrimeFrame"
OutFile "${OUTPUT}"
InstallDir "$PROGRAMFILES64\PrimeFrame"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "PrimeFrame"
VIAddVersionKey /LANG=1033 "FileDescription" "PrimeFrame Installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_TEXT_WELCOME_INFO_TEXT "$WelcomeText"
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE DirectoryPre
!insertmacro MUI_PAGE_DIRECTORY
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_COMPONENTSPAGE_TEXT_TOP "$(ShortcutInstructions)"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

LangString InstallWelcome ${LANG_SIMPCHINESE} "欢迎安装 PrimeFrame。$\r$\n$\r$\n安装前请关闭正在运行的 PrimeFrame。接下来可以选择是否创建桌面快捷方式和开始菜单项。"
LangString InstallWelcome ${LANG_ENGLISH} "Welcome to PrimeFrame Setup.$\r$\n$\r$\nClose PrimeFrame before continuing. You can choose whether to create desktop and Start Menu shortcuts."
LangString UpdateWelcome ${LANG_SIMPCHINESE} "已检测到 PrimeFrame，本次安装将更新现有软件。$\r$\n$\r$\n请先关闭正在运行的 PrimeFrame。安装将使用原目录，并按你的勾选更新快捷方式。"
LangString UpdateWelcome ${LANG_ENGLISH} "PrimeFrame is already installed. Setup will update it in its existing folder.$\r$\n$\r$\nClose PrimeFrame before continuing. Shortcuts will follow your selections."
LangString DesktopOption ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString DesktopOption ${LANG_ENGLISH} "Create a desktop shortcut"
LangString StartMenuOption ${LANG_SIMPCHINESE} "添加到开始菜单"
LangString StartMenuOption ${LANG_ENGLISH} "Add to the Start Menu"
LangString ShortcutInstructions ${LANG_SIMPCHINESE} "请选择要创建的快捷方式。取消勾选后，更新时会移除对应的旧快捷方式。PrimeFrame 必须安装。"
LangString ShortcutInstructions ${LANG_ENGLISH} "Choose the shortcuts to create. Unchecked shortcuts are removed during an update. PrimeFrame is required."

Function .onInit
    ${IfNot} ${RunningX64}
        MessageBox MB_ICONSTOP "PrimeFrame requires 64-bit Windows."
        Abort
    ${EndIf}
    ${IfNot} ${AtLeastBuild} 18362
        MessageBox MB_ICONSTOP "PrimeFrame requires Windows 10 version 1903 or later."
        Abort
    ${EndIf}
    SetRegView 64
    SetShellVarContext all
    StrCpy $IsUpdate 0
    StrCpy $WelcomeText "$(InstallWelcome)"
    ReadRegStr $0 HKLM "Software\PrimeFrame" "InstallDir"
    ${If} $0 != ""
        StrCpy $INSTDIR $0
    ${EndIf}
    IfFileExists "$INSTDIR\primeframe.exe" 0 init_done
        StrCpy $IsUpdate 1
        StrCpy $WelcomeText "$(UpdateWelcome)"
    init_done:
FunctionEnd

Function DirectoryPre
    ${If} $IsUpdate == 1
        Abort
    ${EndIf}
FunctionEnd

Function un.onInit
    SetRegView 64
    SetShellVarContext all
FunctionEnd

Section "PrimeFrame" MainSection
    SectionIn RO
    ; Install the official offline runtime, including on machines without developer tools.
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File "${REDIST}"
    ExecWait '"$PLUGINSDIR\vc_redist.x64.exe" /install /quiet /norestart' $0
    ${If} $0 == 3010
        SetRebootFlag true
    ${ElseIf} $0 != 0
    ${AndIf} $0 != 1638
        MessageBox MB_ICONSTOP "Microsoft Visual C++ Runtime installation failed ($0)."
        Abort
    ${EndIf}

    SetOutPath "$INSTDIR"
    SetOverwrite on
    File "${PAYLOAD}\primeframe.exe"
    File "${PAYLOAD}\*.dll"
    SetOutPath "$INSTDIR\assets\models"
    File "${PAYLOAD}\assets\models\nima_mobilenet.onnx"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    ; Apply the current selections even when updating a previous installation.
    Delete "$DESKTOP\PrimeFrame.lnk"
    Delete "$SMPROGRAMS\PrimeFrame\PrimeFrame.lnk"
    Delete "$SMPROGRAMS\PrimeFrame\Uninstall.lnk"
    RMDir "$SMPROGRAMS\PrimeFrame"
    WriteRegStr HKLM "Software\PrimeFrame" "InstallDir" "$INSTDIR"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "DisplayName" "PrimeFrame"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "DisplayVersion" "${VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "DisplayIcon" "$INSTDIR\primeframe.exe"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "InstallLocation" "$INSTDIR"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "NoModify" 1
    WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "NoRepair" 1
SectionEnd

Section "$(DesktopOption)" DesktopSection
    CreateShortcut "$DESKTOP\PrimeFrame.lnk" "$INSTDIR\primeframe.exe"
SectionEnd

Section "$(StartMenuOption)" StartMenuSection
    CreateDirectory "$SMPROGRAMS\PrimeFrame"
    CreateShortcut "$SMPROGRAMS\PrimeFrame\PrimeFrame.lnk" "$INSTDIR\primeframe.exe"
    CreateShortcut "$SMPROGRAMS\PrimeFrame\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
    ; The generated list removes only the files shipped by this installer.
    !include "${UNINSTALL_FILES}"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR\assets\models"
    RMDir "$INSTDIR\assets"
    RMDir "$INSTDIR"
    Delete "$DESKTOP\PrimeFrame.lnk"
    Delete "$SMPROGRAMS\PrimeFrame\PrimeFrame.lnk"
    Delete "$SMPROGRAMS\PrimeFrame\Uninstall.lnk"
    RMDir "$SMPROGRAMS\PrimeFrame"
    DeleteRegKey HKLM "Software\PrimeFrame"
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame"
SectionEnd
