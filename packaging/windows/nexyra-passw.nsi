; Native offline Windows installer: includes both Rust executables and icon.
; Build on Windows x64 CI with /DARCH=x64 or /DARCH=arm64 and /DBINDIR=path.
; Installer packages native binary pairs built/tested on their matching architectures.
; Installer elevation affects installation only, not application runtime.
Unicode True
!include "MUI2.nsh"
!ifndef VERSION
!define VERSION "0.5.1"
!endif
!ifndef ARCH
!define ARCH "x64"
!endif
!ifndef BINDIR
!define BINDIR "target\release"
!endif
Name "NEXYRA PASSW GENERATOR ${VERSION}"
OutFile "dist\nexyra-passw-${VERSION}-windows-${ARCH}-setup.exe"
InstallDir "$PROGRAMFILES64\Nexyra Passw"
RequestExecutionLevel admin
Icon "assets\icon.ico"
UninstallIcon "assets\icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Section "Application" SEC01
  SetRegView 64
  SetOutPath "$INSTDIR"
  File "${BINDIR}\nexyra-passw.exe"
  File "${BINDIR}\passw.exe"
  File "assets\icon.ico"
  File "assets\fonts\OFL-Montserrat.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Nexyra Passw"
  CreateShortCut "$SMPROGRAMS\Nexyra Passw\Passw Generator.lnk" "$INSTDIR\nexyra-passw.exe" "" "$INSTDIR\icon.ico" 0
  CreateShortCut "$DESKTOP\Nexyra Passw Generator.lnk" "$INSTDIR\nexyra-passw.exe" "" "$INSTDIR\icon.ico" 0
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NexyraPassw" "DisplayName" "NEXYRA PASSW GENERATOR (${ARCH})"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NexyraPassw" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NexyraPassw" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  SetRegView 64
  Delete "$SMPROGRAMS\Nexyra Passw\Passw Generator.lnk"
  RMDir "$SMPROGRAMS\Nexyra Passw"
  Delete "$DESKTOP\Nexyra Passw Generator.lnk"
  Delete "$INSTDIR\nexyra-passw.exe"
  Delete "$INSTDIR\passw.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\OFL-Montserrat.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\NexyraPassw"
  ; Intentionally do NOT delete vaults, key files, recovery backups or TPM keys.
SectionEnd
