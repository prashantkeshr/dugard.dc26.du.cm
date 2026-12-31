; Guard's engine is a Windows service; these put it in and take it out.

!macro GUARD_REMOVE_SERVICE
  ${If} ${FileExists} "$INSTDIR\guard-engine.exe"
    DetailPrint "Stopping Dhurta Guard's engine"
    StrCpy $2 ""
    ${If} $DeleteAppDataCheckboxState = 1
    ${AndIf} $UpdateMode <> 1
      StrCpy $2 "--delete-history"
    ${EndIf}
    nsExec::ExecToLog '"$INSTDIR\guard-engine.exe" uninstall-service $2'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_ICONEXCLAMATION "The engine could not put everything back. If the internet stops working, open Network settings and set DNS back to automatic." /SD IDOK
    ${EndIf}
    ; a helper may hold the file for a few seconds while it finishes
    StrCpy $1 0
    ${Do}
      ClearErrors
      Delete "$INSTDIR\guard-engine.exe"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      Sleep 1000
      IntOp $1 $1 + 1
    ${LoopUntil} $1 > 60
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; the engine runs with full rights, so it only lives where programs cannot change it
  StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
  SetOutPath $INSTDIR
  ; ask about the open window first: cancelling must leave the engine as it was
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !insertmacro GUARD_REMOVE_SERVICE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Starting Dhurta Guard's engine"
  nsExec::ExecToLog '"$INSTDIR\guard-engine.exe" install-service'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONEXCLAMATION "Dhurta Guard was copied, but its engine did not start. Restart the PC, or run the installer again." /SD IDOK
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !insertmacro GUARD_REMOVE_SERVICE
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Dhurta Guard"
  ${EndIf}
!macroend
