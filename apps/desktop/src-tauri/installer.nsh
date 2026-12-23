; A quiet installer skips a file that is still in use and reports success. The
; old app would then start again as if it were the new one, so an update waits
; until the program can be replaced: for the app to end, or a virus scanner.
!macro NSIS_HOOK_PREINSTALL
  ${If} ${Silent}
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $R9 0
    ${DoWhile} $R9 < 60
      ClearErrors
      FileOpen $R8 "$INSTDIR\${MAINBINARYNAME}.exe" a
      ${IfNot} ${Errors}
        FileClose $R8
        ${ExitDo}
      ${EndIf}
      Sleep 250
      IntOp $R9 $R9 + 1
    ${Loop}
    ClearErrors
  ${EndIf}
!macroend
