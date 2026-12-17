; Instalador do Cascata (NSIS 3)
; Gera: Cascata-Setup-<versão>.exe
; Uso:  makensis -DVERSAO=1.0.0 -DEXE=..\target\release\cascata.exe cascata.nsi

Unicode true
SetCompressor /SOLID lzma

!ifndef VERSAO
  !define VERSAO "1.0.0"
!endif
!ifndef EXE
  !define EXE "..\target\release\cascata.exe"
!endif
!ifndef SAIDA
  !define SAIDA "Cascata-Setup-${VERSAO}.exe"
!endif

!define APP      "Cascata"
!define EDITOR   "Kayo Ibiapino"
!define SITE     "https://github.com/fishman2004/cascata"
!define UNINST   "Software\Microsoft\Windows\CurrentVersion\Uninstall\Cascata"

Name "${APP} ${VERSAO}"
OutFile "${SAIDA}"
; Instala só para o usuário: não pede senha de administrador
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "Software\${APP}" "Pasta"
BrandingText "${APP} ${VERSAO}"

VIProductVersion "${VERSAO}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "Instalador do ${APP}"
VIAddVersionKey "CompanyName" "${EDITOR}"
VIAddVersionKey "FileVersion" "${VERSAO}"
VIAddVersionKey "LegalCopyright" "MIT"

!include "MUI2.nsh"
!define MUI_ICON   "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Bem-vindo ao ${APP}"
!define MUI_WELCOMEPAGE_TEXT "O ${APP} monta a lista de bonificações para bater a meta do fornecedor: peneira os clientes, distribui os produtos em cascata e divide o trabalho entre quem vai digitar.$\r$\n$\r$\nNão precisa de permissão de administrador."
!define MUI_FINISHPAGE_RUN "$INSTDIR\cascata.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o ${APP} agora"
!define MUI_FINISHPAGE_LINK "Página do projeto no GitHub"
!define MUI_FINISHPAGE_LINK_LOCATION "${SITE}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Section "Cascata (obrigatório)" SecApp
  SectionIn RO
  ; fecha uma versão aberta antes de atualizar
  nsExec::Exec 'taskkill /IM cascata.exe /F'
  SetOutPath "$INSTDIR"
  File "${EXE}"
  File "..\assets\icon.ico"
  File "..\LICENSE"

  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\cascata.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP} (demonstração).lnk" "$INSTDIR\cascata.exe" "--demo" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\${APP}\Desinstalar ${APP}.lnk" "$INSTDIR\Desinstalar.exe"

  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  WriteRegStr HKCU "Software\${APP}" "Pasta" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "${EDITOR}"
  WriteRegStr HKCU "${UNINST}" "URLInfoAbout" "${SITE}"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
SectionEnd

Section "Atalho na área de trabalho" SecDesk
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\cascata.exe" "" "$INSTDIR\icon.ico"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "O programa, atalhos no menu Iniciar e o desinstalador."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesk} "Um atalho do Cascata na área de trabalho."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  nsExec::Exec 'taskkill /IM cascata.exe /F'
  Delete "$INSTDIR\cascata.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\${APP}.lnk"
  RMDir /r "$SMPROGRAMS\${APP}"
  DeleteRegKey HKCU "${UNINST}"
  DeleteRegKey HKCU "Software\${APP}"
  IfFileExists "$APPDATA\${APP}\*.*" 0 fim
    MessageBox MB_YESNO|MB_ICONQUESTION "Apagar também as configurações salvas (tema, pasta das bases, produtos)?" IDNO fim
    RMDir /r "$APPDATA\${APP}"
  fim:
SectionEnd
