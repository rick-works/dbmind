; DevX installer hooks (included by Tauri's NSIS template).
;
; Goal: upgrading from the old brand "DBmind" (v2.x) must leave only DevX:
;   1. silently uninstall the old DBmind installation (NSIS or MSI entry),
;   2. remove leftover DBmind shortcuts (desktop / Start Menu),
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
Var DevxInstallLoc
Var DevxFirstChar
Var DevxRet
Var DevxWait
Var DevxCheck
Var DevxPrevUpdateMode
Var DevxCtxAll
Var DevxTmp

; Scan one uninstall registry root (HKCU / HKLM) and remove every legacy "DBmind" entry.
; TAG must be a unique lowercase identifier (used to keep Goto labels unique).
!macro DEVX_CLEAN_LEGACY_ROOT ROOT TAG
  StrCpy $DevxPassCount 0
  devx_again_${TAG}:
  IntOp $DevxPassCount $DevxPassCount + 1
  IntCmp $DevxPassCount 5 devx_exit_${TAG} 0 devx_exit_${TAG}
  StrCpy $DevxScanAgain 0
  StrCpy $DevxScanIndex 0
  devx_enum_${TAG}:
    EnumRegKey $DevxEntry ${ROOT} "Software\Microsoft\Windows\CurrentVersion\Uninstall" $DevxScanIndex
    StrCmp $DevxEntry "" devx_done_${TAG}
    IntOp $DevxScanIndex $DevxScanIndex + 1
    ReadRegStr $DevxDisplay "${ROOT}" "Software\Microsoft\Windows\CurrentVersion\Uninstall\$DevxEntry" "DisplayName"
    StrCpy $DevxIsLegacy 0
    StrCmp $DevxDisplay "DBmind" 0 devx_not_display_${TAG}
      StrCpy $DevxIsLegacy 1
      Goto devx_matched_check_${TAG}
    devx_not_display_${TAG}:
    StrCmp $DevxDisplay "" 0 devx_enum_${TAG}
    StrCmp $DevxEntry "DBmind" 0 devx_enum_${TAG}
      StrCpy $DevxIsLegacy 1
    devx_matched_check_${TAG}:
    StrCmp $DevxIsLegacy 0 devx_enum_${TAG}

    StrCpy $DevxLegacyFound 1
    ReadRegStr $DevxUninstall "${ROOT}" "Software\Microsoft\Windows\CurrentVersion\Uninstall\$DevxEntry" "UninstallString"
    ReadRegStr $DevxInstallLoc "${ROOT}" "Software\Microsoft\Windows\CurrentVersion\Uninstall\$DevxEntry" "InstallLocation"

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
      ExecWait '"$DevxUninstall" /S' $DevxRet
      ; NSIS uninstaller copies itself to %TEMP% and returns immediately;
      ; wait until it removes its uninstall registry key (max ~20s).
      StrCpy $DevxWait 0
      devx_wait_${TAG}:
        ReadRegStr $DevxCheck "${ROOT}" "Software\Microsoft\Windows\CurrentVersion\Uninstall\$DevxEntry" "DisplayName"
        StrCmp $DevxCheck "" devx_wait_done_${TAG}
        IntOp $DevxWait $DevxWait + 1
        IntCmp $DevxWait 70 devx_wait_done_${TAG} devx_wait_sleep_${TAG} devx_wait_done_${TAG}
        devx_wait_sleep_${TAG}:
        Sleep 300
        Goto devx_wait_${TAG}
    Goto devx_wait_done_${TAG}

    devx_msi_${TAG}:
      ExecWait '"$SYSDIR\msiexec.exe" /x $DevxEntry /qn /norestart' $DevxRet

    devx_wait_done_${TAG}:
    ; Remove the legacy uninstall key even if the old uninstaller failed/left it behind
    DeleteRegKey ${ROOT} "Software\Microsoft\Windows\CurrentVersion\Uninstall\$DevxEntry"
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
  SetShellVarContext all
  Delete "$DESKTOP\DBmind.lnk"
  Delete "$SMPROGRAMS\DBmind.lnk"
  RMDir /r "$SMPROGRAMS\DBmind"
  ${If} $DevxCtxAll = 1
    SetShellVarContext all
  ${Else}
    SetShellVarContext current
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  StrCpy $DevxLegacyFound 0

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

  !insertmacro DEVX_CLEAN_LEGACY_ROOT HKCU hkcu
  !insertmacro DEVX_CLEAN_LEGACY_ROOT HKLM hklm

  ; Leftovers when the old uninstaller did not remove them
  !insertmacro DEVX_DELETE_OLD_SHORTCUTS
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DBmind"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\DBmind"
  ; Default legacy install dir (never the current DevX dir)
  RMDir /r "$LOCALAPPDATA\DBmind"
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
