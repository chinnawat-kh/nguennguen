Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "StrFunc.nsh"
${StrStr}
Var ElectronUpdate

!define APP_NAME "NguenNguen Rust Preview"
!define APP_ICON "..\..\build\icon.ico"
!ifdef INSTALLER_TEST_ROOT
  !define DESTINATION "${INSTALLER_TEST_ROOT}\app"
  !define SHORTCUT "${INSTALLER_TEST_ROOT}\NguenNguen Test.lnk"
  !define INSTALL_KEY "Software\NguenNguenInstallerTests\${INSTALLER_TEST_ID}\App"
  !define UNINSTALL_KEY "Software\NguenNguenInstallerTests\${INSTALLER_TEST_ID}\Uninstall"
  OutFile "${INSTALLER_TEST_OUTPUT}"
!else
  !define DESTINATION "$LOCALAPPDATA\Programs\NguenNguenRustPreview"
  !define SHORTCUT "$SMPROGRAMS\NguenNguen Rust Preview.lnk"
  !define INSTALL_KEY "Software\NguenNguenRustPreview"
  !define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\NguenNguenRustPreview"
  !ifdef INSTALLER_OUTPUT
    OutFile "${INSTALLER_OUTPUT}"
  !else
    OutFile "..\target\NguenNguen-Rust-Preview-Setup.exe"
  !endif
!endif
!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif

Name "${APP_NAME}"
Caption "NguenNguen Setup"
BrandingText "NguenNguen  |  Rust Preview"
InstallDir "${DESTINATION}"
InstallDirRegKey HKCU "${INSTALL_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!ifndef APP_BINARY
  !define APP_BINARY "..\target\release\nguennguen-desktop.exe"
!endif

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1033 "FileDescription" "NguenNguen Setup for Windows"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileVersion" "${APP_VERSION}.0"
VIAddVersionKey /LANG=1033 "CompanyName" "NguenNguen"
VIAddVersionKey /LANG=1054 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1054 "FileDescription" "NguenNguen Setup for Windows"
VIAddVersionKey /LANG=1054 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1054 "FileVersion" "${APP_VERSION}.0"
VIAddVersionKey /LANG=1054 "CompanyName" "NguenNguen"

!define MUI_ICON "${APP_ICON}"
!define MUI_UNICON "${APP_ICON}"
!define MUI_BGCOLOR "F5F8F7"
!define MUI_TEXTCOLOR "152B27"
!define MUI_ABORTWARNING
!ifdef WELCOME_BITMAP
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${WELCOME_BITMAP}"
!endif
!define MUI_WELCOMEPAGE_TITLE "$(WelcomeTitle)"
!define MUI_WELCOMEPAGE_TEXT "$(WelcomeCopy)"
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE DirectoryPre
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE DirectoryLeave
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(FinishTitle)"
!define MUI_FINISHPAGE_TEXT "$(FinishCopy)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\nguennguen-desktop.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(LaunchCopy)"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_PAGE_CUSTOMFUNCTION_PRE FinishPre
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Thai"

LangString WelcomeTitle ${LANG_ENGLISH} "Welcome to NguenNguen"
LangString WelcomeCopy ${LANG_ENGLISH} "Install NguenNguen Rust Preview ${APP_VERSION} for your Windows account.$\r$\n$\r$\nStart with a new workspace or import a copy of your Electron data after setup. Your original database stays unchanged."
LangString FinishTitle ${LANG_ENGLISH} "NguenNguen is ready"
LangString FinishCopy ${LANG_ENGLISH} "Open NguenNguen now or find it later in the Start menu. You can start a new workspace or import from Electron in the app."
LangString LaunchCopy ${LANG_ENGLISH} "Open NguenNguen"
LangString WelcomeTitle ${LANG_THAI} "ยินดีต้อนรับสู่ NguenNguen"
LangString WelcomeCopy ${LANG_THAI} "ติดตั้ง NguenNguen Rust Preview ${APP_VERSION} สำหรับบัญชี Windows ของคุณ$\r$\n$\r$\nหลังติดตั้ง คุณสามารถสร้างไฟล์ข้อมูลใหม่ หรือนำเข้าสำเนาจาก Electron โดยไม่แก้ไขไฟล์ต้นฉบับ"
LangString FinishTitle ${LANG_THAI} "NguenNguen พร้อมใช้งาน"
LangString FinishCopy ${LANG_THAI} "เปิด NguenNguen ตอนนี้หรือจากเมนู Start ภายหลัง เพื่อเริ่มใช้ไฟล์ใหม่หรือนำเข้าข้อมูลจาก Electron"
LangString LaunchCopy ${LANG_THAI} "เปิด NguenNguen"
LangString DirectoryConflict ${LANG_ENGLISH} "This folder contains files used by another installation. Choose a different folder."
LangString DirectoryConflict ${LANG_THAI} "โฟลเดอร์นี้มีไฟล์ของการติดตั้งอื่นอยู่ กรุณาเลือกโฟลเดอร์อื่น"
LangString UpgradeLocation ${LANG_ENGLISH} "To keep upgrades in place, use the existing installation folder."
LangString UpgradeLocation ${LANG_THAI} "กรุณาใช้โฟลเดอร์เดิมสำหรับการอัปเกรด"

Function .onInit
  ${GetParameters} $0
  ${StrStr} $1 " $0 " " --updated "
  StrCmp $1 "" init_end
  StrCpy $ElectronUpdate 1
  init_end:
  ClearErrors
FunctionEnd

Function FinishPre
  StrCmp $ElectronUpdate 1 0 finish_end
  Abort
  finish_end:
FunctionEnd

Function .onInstSuccess
  StrCmp $ElectronUpdate 1 0 success_end
  Exec '"$INSTDIR\nguennguen-desktop.exe" --migrate-electron'
  success_end:
FunctionEnd

Function DirectoryPre
  ReadRegStr $0 HKCU "${INSTALL_KEY}" "InstallDir"
  StrCmp $0 "" directory_page_end
  IfFileExists "$0\nguennguen-desktop.exe" 0 directory_page_end
  Abort
  directory_page_end:
FunctionEnd

Function CheckDirectory
  ReadRegStr $0 HKCU "${INSTALL_KEY}" "InstallDir"
  StrCmp $0 "" check_files
  IfFileExists "$0\nguennguen-desktop.exe" 0 check_files
  StrCmp $0 $INSTDIR valid
  Push "$(UpgradeLocation)"
  Return
  check_files:
  IfFileExists "$INSTDIR\nguennguen-desktop.exe" conflict
  IfFileExists "$INSTDIR\Uninstall.exe" conflict
  IfFileExists "$INSTDIR\NguenNguen.ico" conflict valid
  conflict:
  Push "$(DirectoryConflict)"
  Return
  valid:
  Push ""
FunctionEnd

Function DirectoryLeave
  Call CheckDirectory
  Pop $0
  StrCmp $0 "" directory_leave_end
  MessageBox MB_OK|MB_ICONEXCLAMATION "$0"
  Abort
  directory_leave_end:
FunctionEnd

Section "NguenNguen Rust Preview"
  Call CheckDirectory
  Pop $0
  StrCmp $0 "" install_files
  MessageBox MB_OK|MB_ICONEXCLAMATION "$0" /SD IDOK
  SetErrorLevel 2
  Abort
  install_files:
  SetOutPath "$INSTDIR"
  File /oname=nguennguen-desktop.exe "${APP_BINARY}"
  File /oname=NguenNguen.ico "${APP_ICON}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "${SHORTCUT}" "$INSTDIR\nguennguen-desktop.exe" "" "$INSTDIR\NguenNguen.ico"
  WriteRegStr HKCU "${INSTALL_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "NguenNguen"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\NguenNguen.ico"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "${SHORTCUT}"
  Delete "$INSTDIR\nguennguen-desktop.exe"
  Delete "$INSTDIR\NguenNguen.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${INSTALL_KEY}"
!ifdef INSTALLER_TEST_ROOT
  DeleteRegKey /ifempty HKCU "Software\NguenNguenInstallerTests\${INSTALLER_TEST_ID}"
!endif
SectionEnd
