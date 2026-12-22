Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif

!define APP_NAME "Orie"
!define APP_EXE "orie.exe"
!define WEBVIEW2_CLIENT "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Name "${APP_NAME}"
OutFile "Orie-Setup-x64-${APP_VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\Orie"
RequestExecutionLevel user
ShowInstDetails show
ShowUninstDetails show

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  SetShellVarContext current
  Call CheckWebView2Runtime
FunctionEnd

Function CheckWebView2Runtime
  ClearErrors
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKLM64 "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKLM32 "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == ""
    MessageBox MB_YESNO|MB_ICONEXCLAMATION "The Microsoft Edge WebView2 Runtime is required. Open Microsoft's installer download page now?" IDNO runtime_missing
    ExecShell "open" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
      MessageBox MB_OK|MB_ICONINFORMATION "Install the WebView2 Runtime, then run the Orie installer again."
    Abort
  ${EndIf}
  Return
  runtime_missing:
    Abort
FunctionEnd

Section "Orie" SEC_ORIE
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "target\x86_64-pc-windows-msvc\release\orie.exe"
  ; Oriel's interface, built by Vite. Cleared first so no old files stay.
  RMDir /r "$INSTDIR\ui"
  SetOutPath "$INSTDIR\ui"
  File /r /x *.map "..\out\ui\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall-Orie.exe"

  WriteRegStr HKCU "Software\Orie" "InstallPath" "$INSTDIR"
  WriteRegStr HKCU "Software\Classes\OrieURL" "" "Orie URL"
  WriteRegStr HKCU "Software\Classes\OrieURL" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\OrieURL\DefaultIcon" "" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\OrieURL\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'
  WriteRegStr HKCU "Software\Classes\OrieHTML" "" "Orie HTML document"
  WriteRegStr HKCU "Software\Classes\OrieHTML\DefaultIcon" "" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\OrieHTML\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'
  WriteRegStr HKCU "Software\Orie\Capabilities" "ApplicationName" "Orie"
  WriteRegStr HKCU "Software\Orie\Capabilities" "ApplicationDescription" "The Orie browser"
  WriteRegStr HKCU "Software\Orie\Capabilities\URLAssociations" "http" "OrieURL"
  WriteRegStr HKCU "Software\Orie\Capabilities\URLAssociations" "https" "OrieURL"
  WriteRegStr HKCU "Software\Orie\Capabilities\FileAssociations" ".htm" "OrieHTML"
  WriteRegStr HKCU "Software\Orie\Capabilities\FileAssociations" ".html" "OrieHTML"
  WriteRegStr HKCU "Software\RegisteredApplications" "Orie" "Software\Orie\Capabilities"

  CreateDirectory "$SMPROGRAMS\Orie"
  CreateShortcut "$SMPROGRAMS\Orie\Orie.lnk" "$INSTDIR\${APP_EXE}"
  CreateShortcut "$SMPROGRAMS\Orie\Uninstall Orie.lnk" "$INSTDIR\Uninstall-Orie.exe"
  CreateShortcut "$DESKTOP\Orie.lnk" "$INSTDIR\${APP_EXE}"

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "DisplayName" "Orie"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "Publisher" "Orie contributors"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "UninstallString" '"$INSTDIR\Uninstall-Orie.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Orie\Orie.lnk"
  Delete "$SMPROGRAMS\Orie\Uninstall Orie.lnk"
  RMDir "$SMPROGRAMS\Orie"
  Delete "$DESKTOP\Orie.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Orie"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Orie"
  DeleteRegKey HKCU "Software\Classes\OrieURL"
  DeleteRegKey HKCU "Software\Classes\OrieHTML"
  DeleteRegKey HKCU "Software\Orie\Capabilities"
  DeleteRegKey HKCU "Software\Orie"
  RMDir /r "$INSTDIR\ui"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\Uninstall-Orie.exe"
  RMDir "$INSTDIR"
SectionEnd
