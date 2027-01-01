!define OLDNAME "Icarus Vanilla+ Mod Manager" ; before 1.6.0

; A copy from the zip can be open somewhere else. It would keep the installed one from opening, so
; ask its window to close.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /IM "${MAINBINARYNAME}.exe"'
  Pop $0
  nsExec::Exec 'taskkill /IM "${OLDNAME}.exe"'
  Pop $1
  ${If} $0 = 0
  ${OrIf} $1 = 0
    Sleep 1500
  ${EndIf}
!macroend

; Takes the place of the app under its earlier name. The settings and the mods stay.
!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLDNAME}" "UninstallString"
  ${If} $0 != ""
    StrCpy $0 $0 -1 1 ; without the quotes
    ${GetParent} $0 $1
    ; A silent setup always adds a desktop shortcut. Only keep it for those who had one.
    ${If} ${Silent}
    ${AndIfNot} ${FileExists} "$DESKTOP\${OLDNAME}.lnk"
      Delete "$DESKTOP\${PRODUCTNAME}.lnk"
    ${EndIf}
    ExecWait '"$0" /S _?=$1' $2 ; waits for it, but then it can't remove itself
    ${If} $2 = 0
      Delete "$0"
      RMDir "$1"
      DeleteRegKey HKCU "Software\Icarus Vanilla+\${OLDNAME}"
      DeleteRegKey /ifempty HKCU "Software\Icarus Vanilla+"
    ${EndIf}
  ${EndIf}
!macroend

; An update of the app by itself can leave these for a moment. Without them the folder goes away too.
!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\*.old"
  Delete "$INSTDIR\*.new"
!macroend
