; DevX installer hooks (included by Tauri's NSIS template).
;
; Goal: upgrading from the old brand "DBmind" (v2.x) must leave only DevX:
;   1. silently uninstall the old DBmind installation (NSIS or MSI entry),
;   2. remove the old DBmind install directories (including custom ones such as
;      D:\app\DBmind), registry keys, file associations, shortcuts and WebView
;      data so no "dbmind" remains on the machine (except the website domain),
;   3. make sure DevX desktop & Start Menu shortcuts exist even in silent /UPDATE
;      mode (Tauri skips shortcut creation in update mode, but a DBmind -> DevX
;      update has no DevX shortcut yet), so Windows Search finds "DevX".
;
; ASCII only: NSIS reads hook files with the system code page.

!include "LogicLib.nsh"

Var DevxLegacyFound
Var DevxScanAgain
Var DevxScanIndex
Var DevxPassCount
Var DevxEntry
Var DevxDisplay
Var DevxIsLegacy
Var DevxUninstall
Var DevxUninstallDir
Var DevxInstallLoc
Var DevxOldDir
Var DevxFirstChar
Var DevxRet
Var DevxWait
Var DevxCheck
Var DevxMsiexec
Var DevxPrevUpdateMode
Var DevxCtxAll
Var DevxTmp
Var DevxLower
Var DevxStrPos

; Remove a directory only when its leaf name is "dbmind" (case-insensitive) and
; it is a rooted local path -- protects arbitrary paths from stale registry data
; and never touches the current DevX install directory.
!macro DEVX_PURGE_LEGACY_DIR DIR
  StrCpy $DevxOldDir "${DIR}"
  StrCpy $DevxFirstChar $DevxOldDir 1
  ${If} $DevxFirstChar == '"'
    StrCpy $DevxOldDir $DevxOldDir "" 1
  ${EndIf}
  StrCpy $DevxFirstChar $DevxOldDir 1 -1
  ${If} $DevxFirstChar == '"'
    StrCpy $DevxOldDir $DevxOldDir -1
  ${EndIf}
  StrCpy $DevxFirstChar $DevxOldDir 1 -1
  ${If} $DevxFirstChar == '\'
    StrCpy $DevxOldDir $DevxOldDir -1
  ${EndIf}
  StrCpy $DevxFirstChar $DevxOldDir 1 -1
  ${If} $DevxFirstChar == '/'
    StrCpy $DevxOldDir $DevxOldDir -1
  ${EndIf}
  ${If} $DevxOldDir != ""
    ${GetFileName} $DevxOldDir $DevxTmp
    ${StrCase} $DevxLower "$DevxTmp" "L"
    ${If} $DevxLower == "dbmind"
      RMDir /r "$DevxOldDir"
      ${If} ${FileExists} "$DevxOldDir\*.*"
        Sleep 300
        RMDir /r "$DevxOldDir"
      ${EndIf}
      ${If} ${FileExists} "$DevxOldDir\*.*"
        Sleep 500
        RMDir /r "$DevxOldDir"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; Scan one uninstall registry root and remove every legacy "DBmind" entry.
; KEY is the uninstall subkey path; TAG must be a unique lowercase identifier.
!macro DEVX_CLEAN_LEGACY_ROOT ROOT KEY TAG
  StrCpy $DevxPassCount 0
  devx_again_${TAG}:
  IntOp $DevxPassCount $DevxPassCount + 1
  IntCmp $DevxPassCount 5 devx_exit_${TAG} 0 devx_exit_${TAG}
  StrCpy $DevxScanAgain 0
  StrCpy $DevxScanIndex 0
  devx_enum_${TAG}:
    EnumRegKey $DevxEntry ${ROOT} "${KEY}" $DevxScanIndex
    StrCmp $DevxEntry "" devx_done_${TAG}
    IntOp $DevxScanIndex $DevxScanIndex + 1
    ReadRegStr $DevxDisplay "${ROOT}" "${KEY}\$DevxEntry" "DisplayName"
    StrCpy $DevxIsLegacy 0
    ${StrCase} $DevxTmp "$DevxDisplay" "L"
    StrCmp $DevxTmp "dbmind" 0 devx_not_display_${TAG}
      StrCpy $DevxIsLegacy 1
      Goto devx_matched_check_${TAG}
    devx_not_display_${TAG}:
    StrCmp $DevxDisplay "" 0 devx_enum_${TAG}
    ${StrCase} $DevxTmp "$DevxEntry" "L"
    StrCmp $DevxTmp "dbmind" 0 devx_enum_${TAG}
      StrCpy $DevxIsLegacy 1
    devx_matched_check_${TAG}:
    StrCmp $DevxIsLegacy 0 devx_enum_${TAG}

    StrCpy $DevxLegacyFound 1
    ReadRegStr $DevxUninstall "${ROOT}" "${KEY}\$DevxEntry" "UninstallString"
    ReadRegStr $DevxInstallLoc "${ROOT}" "${KEY}\$DevxEntry" "InstallLocation"
    StrCpy $DevxUninstallDir ""

    ; MSI entries are keyed by ProductCode GUID ({...})
    StrCpy $DevxFirstChar $DevxEntry 1
    StrCmp $DevxFirstChar "{" devx_msi_${TAG}
    ; NSIS uninstaller path: strip surrounding double quotes
    StrCpy $DevxFirstChar $DevxUninstall 1
    StrCmp $DevxFirstChar '"' 0 devx_noquote_${TAG}
      StrCpy $DevxUninstall $DevxUninstall -1 1
    devx_noquote_${TAG}:
    StrCmp $DevxUninstall "" devx_wait_done_${TAG}
    IfFileExists "$DevxUninstall" 0 devx_wait_done_${TAG}
      ${GetParent} $DevxUninstall $DevxUninstallDir
      ExecWait '"$DevxUninstall" /S' $DevxRet
      ; NSIS uninstaller copies itself to %TEMP% and returns immediately;
      ; wait until it removes its uninstall registry key (max ~20s).
      StrCpy $DevxWait 0
      devx_wait_${TAG}:
        ReadRegStr $DevxCheck "${ROOT}" "${KEY}\$DevxEntry" "DisplayName"
        StrCmp $DevxCheck "" devx_wait_done_${TAG}
        IntOp $DevxWait $DevxWait + 1
        IntCmp $DevxWait 70 devx_wait_done_${TAG} devx_wait_sleep_${TAG} devx_wait_done_${TAG}
        devx_wait_sleep_${TAG}:
        Sleep 300
        Goto devx_wait_${TAG}
    Goto devx_wait_done_${TAG}

    devx_msi_${TAG}:
      ; Use the native 64-bit msiexec on 64-bit Windows: a 32-bit installer stub
      ; may fail to remove a 64-bit MSI package (error 1633/1605).
      StrCpy $DevxMsiexec "$SYSDIR\msiexec.exe"
      ${If} ${RunningX64}
      ${AndIf} ${FileExists} "$WINDIR\Sysnative\msiexec.exe"
        StrCpy $DevxMsiexec "$WINDIR\Sysnative\msiexec.exe"
      ${EndIf}
      ExecWait '"$DevxMsiexec" /x $DevxEntry /qn /norestart' $DevxRet

    devx_wait_done_${TAG}:
    ; Remove leftover install directories (e.g. D:\app\DBmind, %LOCALAPPDATA%\DBmind)
    !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxInstallLoc"
    !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxUninstallDir"
    ; Remove the legacy uninstall key even if the old uninstaller failed/left it behind
    DeleteRegKey ${ROOT} "${KEY}\$DevxEntry"
    StrCpy $DevxScanAgain 1
    Goto devx_done_${TAG}

  devx_done_${TAG}:
  StrCmp $DevxScanAgain 1 devx_again_${TAG}
  devx_exit_${TAG}:
!macroend

!macro DEVX_DELETE_OLD_SHORTCUTS
  ; Remember the installer's shell context (current user / all users): this
  ; macro scans both, and Tauri's shortcut functions rely on the original one.
  ${If} ${ShellVarContextAll}
    StrCpy $DevxCtxAll 1
  ${Else}
    StrCpy $DevxCtxAll 0
  ${EndIf}
  SetShellVarContext current
  Delete "$DESKTOP\DBmind.lnk"
  Delete "$SMPROGRAMS\DBmind.lnk"
  RMDir /r "$SMPROGRAMS\DBmind"
  Delete "$SMSTARTUP\DBmind.lnk"
  Delete "$APPDATA\Microsoft\Windows\Recent\DBmind*.lnk"
  Delete "$APPDATA\Microsoft\Windows\Recent\dbmind*.lnk"
  SetShellVarContext all
  Delete "$DESKTOP\DBmind.lnk"
  Delete "$SMPROGRAMS\DBmind.lnk"
  RMDir /r "$SMPROGRAMS\DBmind"
  Delete "$SMSTARTUP\DBmind.lnk"
  ${If} $DevxCtxAll = 1
    SetShellVarContext all
  ${Else}
    SetShellVarContext current
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  StrCpy $DevxLegacyFound 0

  ; If /UPDATE inherited a DBmind-named install directory (e.g. a DevX registry
  ; entry still pointing at ...\DBmind), install to a clean DevX directory.
  ${GetFileName} $INSTDIR $DevxTmp
  ${StrCase} $DevxLower "$DevxTmp" "L"
  ${If} $DevxLower == "dbmind"
    StrCpy $INSTDIR "$LOCALAPPDATA\DevX"
    CreateDirectory "$INSTDIR"
    SetOutPath "$INSTDIR"
  ${EndIf}

  ; Stop old DBmind processes (hidden helper, no console window).
  ; The installer itself may have been spawned by dbmind-desktop.exe, so never
  ; use /T on it -- that would kill this installer too. Its children are
  ; dbmind-web / dbmind-mcp / java and are handled separately.
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /F /IM dbmind-desktop.exe'
  Pop $DevxTmp
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /F /IM dbmind-web.exe /T'
  Pop $DevxTmp
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /F /IM dbmind-mcp.exe /T'
  Pop $DevxTmp
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /F /IM dbmind.exe /T'
  Pop $DevxTmp

  !insertmacro DEVX_CLEAN_LEGACY_ROOT HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall" hkcu
  !insertmacro DEVX_CLEAN_LEGACY_ROOT HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall" hklm
  !insertmacro DEVX_CLEAN_LEGACY_ROOT HKLM "Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall" wow

  ; Old install directories recorded by previous versions (NSIS default value
  ; and WiX/MSI "InstallDir" named value, per-user and per-machine views)
  ReadRegStr $DevxTmp HKCU "Software\dbmind\DBmind" ""
  !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxTmp"
  ReadRegStr $DevxTmp HKCU "Software\dbmind\DBmind" "InstallDir"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxTmp"
  ReadRegStr $DevxTmp HKLM "Software\dbmind\DBmind" ""
  !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxTmp"
  ReadRegStr $DevxTmp HKLM "Software\dbmind\DBmind" "InstallDir"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxTmp"
  ReadRegStr $DevxTmp HKLM "Software\WOW6432Node\dbmind\DBmind" ""
  !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxTmp"
  ReadRegStr $DevxTmp HKLM "Software\WOW6432Node\dbmind\DBmind" "InstallDir"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$DevxTmp"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$LOCALAPPDATA\DBmind"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$APPDATA\DBmind"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$PROGRAMFILES\DBmind"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$PROGRAMFILES64\DBmind"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$PROGRAMFILES32\DBmind"
  !insertmacro DEVX_PURGE_LEGACY_DIR "$LOCALAPPDATA\Programs\DBmind"

  ; Old brand registry keys and file associations
  DeleteRegKey HKCU "Software\dbmind"
  DeleteRegKey HKLM "Software\dbmind"
  DeleteRegKey HKLM "Software\WOW6432Node\dbmind"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DBmind"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\DBmind"
  DeleteRegKey HKLM "Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\DBmind"
  DeleteRegKey HKCU "Software\Classes\DBmind Database"
  DeleteRegKey HKCU "Software\Classes\DBMind.Database"
  DeleteRegKey HKLM "Software\Classes\DBmind Database"
  DeleteRegKey HKLM "Software\Classes\DBMind.Database"
  DeleteRegKey HKCU "Software\Classes\Applications\dbmind-desktop.exe"
  DeleteRegKey HKCU "Software\Classes\.db\OpenWithList\dbmind-desktop.exe"
  DeleteRegValue HKCU "Software\Classes\.db\OpenWithProgids" "DBmind Database"
  DeleteRegValue HKCU "Software\Classes\.db\OpenWithProgids" "DBMind.Database"
  DeleteRegValue HKCU "Software\Classes\.db" "DBMind Database_backup"
  DeleteRegValue HKCU "Software\Classes\.db" "DBmind Database_backup"
  ; The old installer also stored backup values whose *data* names DBmind
  ReadRegStr $DevxTmp HKCU "Software\Classes\.db" "Database File_backup"
  ${StrCase} $DevxLower "$DevxTmp" "L"
  ${StrLoc} $DevxStrPos $DevxLower "dbmind" ">"
  ${If} $DevxStrPos != ""
    DeleteRegValue HKCU "Software\Classes\.db" "Database File_backup"
  ${EndIf}
  ; MIME type of .db was application/x-dbmind-database
  ReadRegStr $DevxTmp HKCU "Software\Classes\.db" "Content Type"
  ${StrCase} $DevxLower "$DevxTmp" "L"
  ${StrLoc} $DevxStrPos $DevxLower "dbmind" ">"
  ${If} $DevxStrPos != ""
    WriteRegStr HKCU "Software\Classes\.db" "Content Type" "application/x-devx-database"
  ${EndIf}

  ; Leftovers when the old uninstaller did not remove them
  !insertmacro DEVX_DELETE_OLD_SHORTCUTS

  ; Legacy WebView2 profile directory: move to the DevX identifier when the
  ; target is absent/empty, otherwise drop the old cache directory.
  StrCpy $DevxTmp "$LOCALAPPDATA\com.devx.desktop"
  ${If} ${FileExists} "$DevxTmp\*.*"
    RMDir /r "$LOCALAPPDATA\com.dbmind.desktop"
  ${Else}
    RMDir "$DevxTmp"
    Rename "$LOCALAPPDATA\com.dbmind.desktop" "$DevxTmp"
    ${If} ${FileExists} "$LOCALAPPDATA\com.dbmind.desktop\*.*"
      RMDir /r "$LOCALAPPDATA\com.dbmind.desktop"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro DEVX_DELETE_OLD_SHORTCUTS

  ; Silent in-app update from DBmind runs with /S /UPDATE /R:
  ; Tauri's template skips shortcut creation in update mode, and there was no
  ; DevX shortcut before -> create both now so desktop icon / Windows Search work.
  ${If} $UpdateMode = 1
  ${AndIf} $DevxLegacyFound = 1
    StrCpy $DevxPrevUpdateMode $UpdateMode
    StrCpy $UpdateMode 0
    Call CreateOrUpdateStartMenuShortcut
    Call CreateOrUpdateDesktopShortcut
    StrCpy $UpdateMode $DevxPrevUpdateMode
  ${EndIf}
!macroend
