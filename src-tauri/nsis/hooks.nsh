; Orianna NSIS Lifecycle Hooks
; - Post-install: clear any stale per-user Compatibility RUNASADMIN flag that blocks HKCU\Run.
; - Pre-uninstall: cleanly remove native Windows Registry Run autostart value.

!macro NSIS_HOOK_POSTINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\orianna.exe"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Orianna"
!macroend
