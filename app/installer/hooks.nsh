; A copy from the zip can be open somewhere else. It would keep the installed one from opening, so
; ask its window to close.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /IM "${MAINBINARYNAME}.exe"'
  Pop $0
  ${If} $0 = 0
    Sleep 1500
  ${EndIf}
!macroend

; An update of the app by itself can leave these for a moment. Without them the folder goes away too.
!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\*.old"
  Delete "$INSTDIR\*.new"
!macroend
