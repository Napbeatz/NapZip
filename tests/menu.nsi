; Runs the installer hooks alone, for tests/menu.ps1.
Unicode true
!define MAINBINARYNAME "NapZip"
!include "..\src-tauri\windows\hooks.nsh"
Name "menu"
OutFile "menu-test.exe"
RequestExecutionLevel user
SilentInstall silent
InstallDir "$TEMP\NapZip menu test"
!include "FileFunc.nsh"
Section
  ${GetParameters} $0
  StrCmp $0 "remove" remove
    !insertmacro NSIS_HOOK_POSTINSTALL
    Goto done
  remove:
    !insertmacro NSIS_HOOK_POSTUNINSTALL
  done:
SectionEnd
