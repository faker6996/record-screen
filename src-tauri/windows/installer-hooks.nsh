; The app adds itself to the programs that start at login, see `launch_on_login.rs`.
!macro NSIS_HOOK_POSTUNINSTALL
  ; An update also runs the uninstaller, and must keep the user's choice.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RecordScreenDesktop"
  ${EndIf}
!macroend
