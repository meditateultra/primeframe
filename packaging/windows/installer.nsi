Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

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
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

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
    ReadRegStr $0 HKLM "Software\PrimeFrame" "InstallDir"
    ${If} $0 != ""
        StrCpy $INSTDIR $0
    ${EndIf}
FunctionEnd

Function un.onInit
    SetRegView 64
    SetShellVarContext all
FunctionEnd

Section "PrimeFrame"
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
    File "${PAYLOAD}\primeframe.exe"
    File "${PAYLOAD}\*.dll"
    SetOutPath "$INSTDIR\assets\models"
    File "${PAYLOAD}\assets\models\nima_mobilenet.onnx"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateDirectory "$SMPROGRAMS\PrimeFrame"
    CreateShortcut "$SMPROGRAMS\PrimeFrame\PrimeFrame.lnk" "$INSTDIR\primeframe.exe"
    CreateShortcut "$SMPROGRAMS\PrimeFrame\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
    CreateShortcut "$DESKTOP\PrimeFrame.lnk" "$INSTDIR\primeframe.exe"
    WriteRegStr HKLM "Software\PrimeFrame" "InstallDir" "$INSTDIR"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "DisplayName" "PrimeFrame"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "DisplayVersion" "${VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "DisplayIcon" "$INSTDIR\primeframe.exe"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "InstallLocation" "$INSTDIR"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "NoModify" 1
    WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PrimeFrame" "NoRepair" 1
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
