; Prism Reference Manager installer hooks.
; The uninstaller removes the program's own install folder (handled by the standard
; uninstaller, which deletes only the files it installed) and the program's own settings
; folders below. It never touches research libraries, which live in folders the person
; chose (by default Documents\Prism Reference Libraries).

; prism-rm:// links open items in the program (for this user only).
; Shortcuts on an update. A hub, an app's own update, or anything that runs this installer with /UPDATE installs over a
; program it finds already there, and Tauri's installer then keeps the shortcuts that exist but makes none. A program whose
; folder was there without any shortcut would stay without a Start menu entry or a desktop icon (Prism Codebook 0.1.1 did,
; 2026-12-12). So when neither shortcut exists after an update, both are made, as a first installation makes them. A
; shortcut the person removed while the other remains is not put back, and /NS still means no shortcuts. The same block is
; in each of the suite's Tauri installers.
!macro SUITE_SHORTCUTS_AFTER_UPDATE
  ${If} $UpdateMode = 1
  ${AndIf} $NoShortcutMode <> 1
  ${AndIfNot} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
  ${AndIfNot} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${AndIfNot} ${FileExists} "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
    ; Tauri's own functions make the shortcuts, so they are the same as a first installation's. They make nothing in
    ; update mode, so it is set aside while they run.
    StrCpy $UpdateMode 0
    Call CreateOrUpdateStartMenuShortcut
    Call CreateOrUpdateDesktopShortcut
    StrCpy $UpdateMode 1
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro SUITE_SHORTCUTS_AFTER_UPDATE
  WriteRegStr HKCU "Software\Classes\prism-rm" "" "URL:Prism Reference Manager link"
  WriteRegStr HKCU "Software\Classes\prism-rm" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\prism-rm\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "Software\Classes\prism-rm\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; Only the link registration this program added.
    DeleteRegKey HKCU "Software\Classes\prism-rm"
    SetShellVarContext current
    ; Settings, device id and window state.
    RmDir /r "$APPDATA\org.prism.referencemanager"
    ; Embedded web view cache for this program only.
    RmDir /r "$LOCALAPPDATA\org.prism.referencemanager"
  ${EndIf}
!macroend
