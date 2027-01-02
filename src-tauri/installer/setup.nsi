Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2
RequestExecutionLevel user
SetCompressor /SOLID lzma
{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{else}}
{{#each additional_plugins_paths}}
!addplugindir "{{this}}"
{{/each}}
{{/if}}
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh
!include WordFunc.nsh
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!define BUNDLEID "{{bundle_id}}"
!include "shell.nsh"

!define APP "{{product_name}}"
!define EXE "{{main_binary_name}}.exe"
!define VERSION "{{version}}"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!define PUBLISHER "{{manufacturer}}"
!define PATHKEY "Software\${PUBLISHER}\${APP}"
!define WV "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Name "${APP}"
Caption "${APP}  /  Setup  ${VERSION}"
BrandingText "Fraille   /   Windows x64"
OutFile "{{out_file}}"
InstallDir "$LOCALAPPDATA\${APP}"
VIProductVersion "{{version_with_build}}"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "CompanyName" "{{manufacturer}}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "LegalCopyright" "Fraille"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ICON "{{installer_icon}}"
!define MUI_UNICON "{{uninstaller_icon}}"
!define MUI_WELCOMEFINISHPAGE_BITMAP "{{sidebar_image}}"
!define MUI_BGCOLOR "080808"
!define MUI_TEXTCOLOR "F5F5F5"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install ${APP}  ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Set up MyMFC for your Windows account.$\r$\n$\r$\nYour wallets, settings, history and local node data stay in your existing profile.$\r$\n$\r$\nMining is optional and never starts during setup. WebView2 needs an internet connection if missing."
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE DirectoryPre
!insertmacro MUI_PAGE_DIRECTORY
!define MUI_COMPONENTSPAGE_TEXT_TOP "Mining components are selected by default. Clear this option for a wallet-only installation."
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch MyMFC"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_FINISHPAGE_TEXT "MyMFC is ready. Open it from the Start menu. Review your wallet and mining settings before starting a session."
!define MUI_FORCECLASSICCONTROLS
!insertmacro MUI_PAGE_FINISH
!undef MUI_FORCECLASSICCONTROLS
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Remove MyMFC and its shortcuts? Your wallet, contacts, settings, mining components and node data will stay in $LOCALAPPDATA\${BUNDLEID}."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var UpdateMode
Var Existing
Var LockHandle
Var Stage

!macro GuardProfile Prefix
Function ${Prefix}Guard
  SetRegView 64
  SetShellVarContext current
  System::Call 'kernel32::CreateMutexW(p 0,i 0,w "Local\${BUNDLEID}.Setup") p.r0 ?e'
  Pop $1
  ${If} $0 == 0
  ${OrIf} $1 == 183
    MessageBox MB_ICONSTOP|MB_OK "Another setup is running." /SD IDOK
    Abort
  ${EndIf}
  StrCpy $5 30
  retry:
  IfFileExists "$LOCALAPPDATA\${BUNDLEID}\instance.lock" 0 done
  ; The running app holds this file for its entire lifetime, even in the tray.
  System::Call 'kernel32::CreateFileW(w "$LOCALAPPDATA\${BUNDLEID}\instance.lock",i 0x80000000,i 0,p 0,i 3,i 0,p 0)p.r0'
  StrCpy $LockHandle $0
  ${If} $LockHandle == -1
    ${If} $UpdateMode == 1
    ${AndIf} $5 > 0
      IntOp $5 $5 - 1
      Sleep 250
      Goto retry
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Finish any transfer or mining session, then quit MyMFC from the tray. Select Retry when it has closed." /SD IDCANCEL IDRETRY retry
    Abort
  ${EndIf}
  done:
FunctionEnd
!macroend
!insertmacro GuardProfile ""
!insertmacro GuardProfile "un."

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP|MB_OK "MyMFC requires Windows x64." /SD IDOK
    Abort
  ${EndIf}
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
  Call Guard
  ReadRegStr $Existing HKCU "${PATHKEY}" ""
  ${If} $UpdateMode == 1
  ${AndIf} $Existing == ""
    Abort
  ${EndIf}
  ReadRegStr $0 HKCU "${KEY}" "DisplayVersion"
  ${If} $0 != ""
    nsis_tauri_utils::SemverCompare "${VERSION}" "$0"
    Pop $1
    ${If} $1 == -1
      MessageBox MB_ICONSTOP|MB_OK "A newer version of MyMFC is already installed." /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
  ${If} $Existing != ""
    StrCpy $INSTDIR $Existing
    ClearErrors
  ${EndIf}
FunctionEnd
Function DirectoryPre
  ${If} $Existing != ""
    Abort
  ${EndIf}
FunctionEnd

Function RequireWebView
  retry:
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WV}" "pv"
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKCU "SOFTWARE\${WV}" "pv"
  StrCmp $0 "" 0 done
  MessageBox MB_OKCANCEL|MB_ICONINFORMATION "MyMFC requires Microsoft Edge WebView2. Download and install the runtime now?" /SD IDOK IDCANCEL failed
  InitPluginsDir
  File "/oname=$PLUGINSDIR\WebView2Setup.exe" "{{webview2_bootstrapper_path}}"
  ClearErrors
  ExecWait '"$PLUGINSDIR\WebView2Setup.exe" /silent /install' $0
  IfErrors problem
  StrCmp $0 0 done
  problem:
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "WebView2 setup failed. Check your connection and try again." /SD IDCANCEL IDRETRY retry
  failed:
  Abort "WebView2 is required."
  done:
FunctionEnd

!macro Shortcut Link
  CreateShortcut "${Link}" "$INSTDIR\${EXE}"
  !insertmacro SetLnkAppUserModelId "${Link}"
!macroend

Section "MyMFC" Core
  SectionIn RO
  ${If} $Existing == ""
    IfFileExists "$INSTDIR\${EXE}" conflict
    IfFileExists "$INSTDIR\uninstall.exe" conflict
  ${EndIf}
  Goto safe
  conflict:
  MessageBox MB_ICONSTOP|MB_OK "This folder already contains an application. Choose an empty folder." /SD IDOK
  Abort
  safe:
  StrCmp $INSTDIR "$LOCALAPPDATA\${BUNDLEID}" conflict
  Call RequireWebView
  ClearErrors
  SetOutPath "$INSTDIR"
  IfErrors noStage
  GetTempFileName $Stage "$INSTDIR"
  IfErrors noStage
  StrCmp $Stage "" noStage
  Delete "$Stage"
  IfErrors noStage
  CreateDirectory "$Stage"
  IfErrors noStage
  SetOutPath "$Stage"
  IfErrors fail
  File "/oname=${EXE}" "{{main_binary_path}}"
  IfErrors fail
  WriteUninstaller "$Stage\uninstall.exe"
  IfErrors fail
  SetOutPath "$INSTDIR"
  ClearErrors
  IfFileExists "$INSTDIR\${EXE}" 0 +2
    Rename "$INSTDIR\${EXE}" "$Stage\original.exe"
  IfErrors fail
  IfFileExists "$INSTDIR\uninstall.exe" 0 +2
    Rename "$INSTDIR\uninstall.exe" "$Stage\original-uninstall.exe"
  IfErrors rollback
  Rename "$Stage\${EXE}" "$INSTDIR\${EXE}"
  IfErrors rollback
  Rename "$Stage\uninstall.exe" "$INSTDIR\uninstall.exe"
  IfErrors undoApp
  ClearErrors
  WriteRegStr HKCU "${PATHKEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${KEY}" "Publisher" "{{manufacturer}}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${KEY}" "MainBinaryName" "${EXE}"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" {{estimated_size}}
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  IfErrors undoInstall
  Delete "$Stage\original.exe"
  Delete "$Stage\original-uninstall.exe"
  RMDir "$Stage"
  !insertmacro Shortcut "$SMPROGRAMS\${APP}.lnk"
  Goto done
  undoInstall:
  Delete "$INSTDIR\uninstall.exe"
  undoApp:
  Delete "$INSTDIR\${EXE}"
  rollback:
  Rename "$Stage\original.exe" "$INSTDIR\${EXE}"
  Rename "$Stage\original-uninstall.exe" "$INSTDIR\uninstall.exe"
  fail:
  SetOutPath "$INSTDIR"
  Delete "$Stage\${EXE}"
  Delete "$Stage\uninstall.exe"
  RMDir "$Stage"
  noStage:
  Abort "Cannot replace program files. Check permissions and free space."
  done:
SectionEnd

Section "Mining components" Mining
  ; Preserve wallet-only installs during in-app updates. Silent clean installs
  ; still download nothing. Existing miners get a separate verified directory.
  ${If} $UpdateMode == 1
    IfFileExists "$LOCALAPPDATA\${BUNDLEID}\components\1.10.4\mfc-node.exe" refresh
    IfFileExists "$LOCALAPPDATA\${BUNDLEID}\components\1.10.2\mfc-node.exe" refresh done
  ${Else}
    IfSilent done
  ${EndIf}
  refresh:
  InitPluginsDir
  File "/oname=$PLUGINSDIR\install-components.ps1" "{{tauri_dir}}\..\scripts\install-components.ps1"
  retry:
  nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -File "$PLUGINSDIR\install-components.ps1"'
  Pop $0
  StrCmp $0 0 done
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Mining components could not be verified. Check your connection and PowerShell policy. Retry or cancel this download to keep MyMFC without mining." /SD IDCANCEL IDRETRY retry
  done:
SectionEnd
Section /o "Desktop shortcut" Desktop
  !insertmacro Shortcut "$DESKTOP\${APP}.lnk"
SectionEnd

Section -Finish
  ${If} $LockHandle != ""
    System::Call 'kernel32::CloseHandle(p $LockHandle)'
  ${EndIf}
  ${If} $UpdateMode == 1
    SetOutPath "$INSTDIR"
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Core} "All-in-one desktop app for MFCoin 2.0. Includes a wallet, network explorer, mining controls and a Start menu shortcut."
  !insertmacro MUI_DESCRIPTION_TEXT ${Desktop} "Add a MyMFC shortcut to this desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${Mining} "Download and verify the unsigned MFC node, CUDA miner and chain specification. Requires internet. No mining starts."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function un.onInit
  Call un.Guard
  ReadRegStr $0 HKCU "${PATHKEY}" ""
  ${If} $INSTDIR != $0
    Abort
  ${EndIf}
FunctionEnd
!macro RemoveShortcut Link
  !insertmacro IsShortcutTarget "${Link}" "$INSTDIR\${EXE}"
  Pop $0
  StrCmp $0 1 0 +2
    Delete "${Link}"
!macroend
Section Uninstall
  ClearErrors
  Delete "$INSTDIR\${EXE}"
  IfErrors 0 +2
    Abort "Quit MyMFC before uninstalling."
  !insertmacro RemoveShortcut "$SMPROGRAMS\${APP}.lnk"
  !insertmacro RemoveShortcut "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegValue HKCU "${PATHKEY}" ""
  DeleteRegKey /ifempty HKCU "${PATHKEY}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
