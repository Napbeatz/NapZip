; NapZip — installer hooks (current user only, no administrator rights)
;  - registers the archive file type and lists NapZip in "Open with" and in
;    Windows' Default apps page; it never takes over a file type by itself
;  - adds one "NapZip" menu to File Explorer's right-click menu
; The installer is a 32-bit program: SetRegView 64 writes where Explorer reads.

!define NZ_PROGID "NapZip.Archive"
!define NZ_CAP "Software\NapZip\Capabilities"

; %1 is given once per file; the app gathers files that arrive together.
; "Player" lifts Explorer's limit of 15 selected files.
!macro NZ_VERB KEY TEXT ARG
  WriteRegStr HKCU "${KEY}" "" "${TEXT}"
  WriteRegStr HKCU "${KEY}" "Icon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "${KEY}" "MultiSelectModel" "Player"
  WriteRegStr HKCU "${KEY}\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" ${ARG} "%1"'
!macroend

; The menu itself. For archives it has the same key name as the one for every
; file ("*"): Explorer then shows only the first, which has all the commands.
!macro NZ_MENU KEY
  WriteRegStr HKCU "${KEY}" "MUIVerb" "NapZip"
  WriteRegStr HKCU "${KEY}" "SubCommands" ""
  WriteRegStr HKCU "${KEY}" "Icon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "${KEY}" "MultiSelectModel" "Player"
!macroend

!macro NZ_COMPRESS KEY
  !insertmacro NZ_VERB "${KEY}\shell\3Zip" "ضغط إلى ZIP" "--zip"
  !insertmacro NZ_VERB "${KEY}\shell\4Options" "ضغط بخيارات…" "--compress"
!macroend

!macro NZ_EXT_ADD EXT
  WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${NZ_PROGID}" ""
  WriteRegStr HKCU "${NZ_CAP}\FileAssociations" ".${EXT}" "${NZ_PROGID}"
  !insertmacro NZ_MENU "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip"
  !insertmacro NZ_VERB "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip\shell\1Here" "فك هنا" "--here"
  !insertmacro NZ_VERB "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip\shell\2Folder" "فك في مجلد باسمه" "--folder"
  !insertmacro NZ_COMPRESS "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip"
!macroend

!macro NZ_EXT_REMOVE EXT
  DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${NZ_PROGID}"
  DeleteRegKey /ifempty HKCU "Software\Classes\.${EXT}\OpenWithProgids"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip"
  ; 1.0.x: four separate commands
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip1Here"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.${EXT}\shell\NapZip2Folder"
  DeleteRegKey /ifempty HKCU "Software\Classes\SystemFileAssociations\.${EXT}\shell"
  DeleteRegKey /ifempty HKCU "Software\Classes\SystemFileAssociations\.${EXT}"
!macroend

!macro NZ_ALL DO
  !insertmacro NZ_EXT_${DO} "zip"
  !insertmacro NZ_EXT_${DO} "7z"
  !insertmacro NZ_EXT_${DO} "rar"
  !insertmacro NZ_EXT_${DO} "tar"
  !insertmacro NZ_EXT_${DO} "gz"
  !insertmacro NZ_EXT_${DO} "tgz"
  !insertmacro NZ_EXT_${DO} "bz2"
  !insertmacro NZ_EXT_${DO} "tbz2"
  !insertmacro NZ_EXT_${DO} "xz"
  !insertmacro NZ_EXT_${DO} "txz"
  !insertmacro NZ_EXT_${DO} "zst"
  !insertmacro NZ_EXT_${DO} "tzst"
  !insertmacro NZ_EXT_${DO} "lzma"
  !insertmacro NZ_EXT_${DO} "cab"
  !insertmacro NZ_EXT_${DO} "arj"
  !insertmacro NZ_EXT_${DO} "lzh"
  !insertmacro NZ_EXT_${DO} "001"
  !insertmacro NZ_EXT_${DO} "iso"
  !insertmacro NZ_EXT_${DO} "wim"
!macroend

!macro NZ_CLEAN
  !insertmacro NZ_ALL REMOVE
  DeleteRegKey HKCU "Software\Classes\*\shell\NapZip"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\NapZip"
  DeleteRegKey HKCU "Software\Classes\*\shell\NapZip3Zip"
  DeleteRegKey HKCU "Software\Classes\*\shell\NapZip4Options"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\NapZip3Zip"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\NapZip4Options"
  DeleteRegKey HKCU "Software\Classes\${NZ_PROGID}"
  DeleteRegValue HKCU "Software\RegisteredApplications" "NapZip"
  DeleteRegKey HKCU "Software\NapZip\Capabilities"
  DeleteRegKey /ifempty HKCU "Software\NapZip"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  SetRegView 64
  !insertmacro NZ_CLEAN

  WriteRegStr HKCU "Software\Classes\${NZ_PROGID}" "" "ملف مضغوط"
  WriteRegStr HKCU "Software\Classes\${NZ_PROGID}\DefaultIcon" "" "$INSTDIR\archive.ico"
  WriteRegStr HKCU "Software\Classes\${NZ_PROGID}\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  WriteRegStr HKCU "${NZ_CAP}" "ApplicationName" "NapZip"
  WriteRegStr HKCU "${NZ_CAP}" "ApplicationDescription" "فتح الملفات المضغوطة وإنشاؤها"
  WriteRegStr HKCU "${NZ_CAP}" "ApplicationIcon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "Software\RegisteredApplications" "NapZip" "${NZ_CAP}"
  !insertmacro NZ_ALL ADD

  !insertmacro NZ_MENU "Software\Classes\*\shell\NapZip"
  !insertmacro NZ_COMPRESS "Software\Classes\*\shell\NapZip"
  !insertmacro NZ_MENU "Software\Classes\Directory\shell\NapZip"
  !insertmacro NZ_COMPRESS "Software\Classes\Directory\shell\NapZip"
  SetRegView lastused

  ; Ask Explorer to notice the new file type.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  SetRegView 64
  !insertmacro NZ_CLEAN
  SetRegView lastused
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
