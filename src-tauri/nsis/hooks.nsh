; Orianna NSIS Uninstall Cleanup Hook
; Cleanly removes native Windows Registry Run autostart value on uninstall (no Task Scheduler).

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Orianna"
!macroend
