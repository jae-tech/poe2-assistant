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

; Uninstalling removes everything the app made, unless the player unticks it.
; An installer that replaces the app may run the uninstaller first, and must
; keep the data. It runs it in place; Windows and players run a copy in the
; temporary folder.
!macro DELETE_DATA_UNLESS_REINSTALLING
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEDIR != $INSTDIR
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
!macroend
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.TickDeleteData

; Tries for up to 15 seconds: the web view and the calculator end a moment
; after the app, and their files cannot be deleted before that.
!macro DELETE_FOLDER folder
  StrCpy $R9 0
  ${DoWhile} $R9 < 60
    RMDir /r "${folder}"
    ${IfNot} ${FileExists} "${folder}\*.*"
      ${ExitDo}
    ${EndIf}
    Sleep 250
    IntOp $R9 $R9 + 1
  ${Loop}
!macroend

Var OwnEngineFolder

!macro NSIS_HOOK_PREUNINSTALL
  ; A silent uninstaller has no check box.
  ${If} ${Silent}
    !insertmacro DELETE_DATA_UNLESS_REINSTALLING
  ${EndIf}

  ; Only a folder with this file is surely the app's own.
  StrCpy $OwnEngineFolder 0
  ${If} ${FileExists} "$INSTDIR\engine\pob\server.lua"
    StrCpy $OwnEngineFolder 1
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; Files of older versions, which this uninstaller does not know.
    ${If} $OwnEngineFolder = 1
      !insertmacro DELETE_FOLDER "$INSTDIR\engine"
      RMDir "$INSTDIR"
    ${EndIf}

    ; The updater leaves every installer it downloaded.
    FindFirst $R8 $R9 "$TEMP\${PRODUCTNAME}-*-updater-*"
    ${DoWhile} $R9 != ""
      RMDir /r "$TEMP\$R9"
      FindNext $R8 $R9
    ${Loop}
    FindClose $R8

    ; Written by startup.rs and notice.rs.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunNotification" "StartupTNoti${PRODUCTNAME}"
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"

    ${If} $DeleteAppDataCheckboxState = 1
      DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\${BUNDLEID}"
      ; What Windows itself notes about the app: notifications, the menu of its
      ; taskbar button, and whether its tray icon is shown.
      DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\PushNotifications\Backup\${BUNDLEID}"
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Search\JumplistData" "${BUNDLEID}"
      StrCpy $R8 0
      ${Do}
        EnumRegKey $R9 HKCU "Control Panel\NotifyIconSettings" $R8
        ${If} $R9 == ""
          ${ExitDo}
        ${EndIf}
        ReadRegStr $R7 HKCU "Control Panel\NotifyIconSettings\$R9" "ExecutablePath"
        ${If} $R7 == "$INSTDIR\${MAINBINARYNAME}.exe"
          DeleteRegKey HKCU "Control Panel\NotifyIconSettings\$R9"
        ${Else}
          IntOp $R8 $R8 + 1
        ${EndIf}
      ${Loop}

      !insertmacro DELETE_FOLDER "$APPDATA\${BUNDLEID}"
      !insertmacro DELETE_FOLDER "$LOCALAPPDATA\${BUNDLEID}"
    ${EndIf}
  ${EndIf}
!macroend
