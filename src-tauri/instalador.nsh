; Ganchos del instalador de Astro: deja apuntado el idioma elegido al instalar,
; para que el programa arranque en ese idioma (luego se cambia dentro).
!macro NSIS_HOOK_POSTINSTALL
  FileOpen $0 "$INSTDIR\idioma.txt" w
  FileWrite $0 "$LANGUAGE"
  FileClose $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\idioma.txt"
!macroend
