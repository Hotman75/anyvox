; Additions to Tauri's installer.
;
; Tauri only knows its own data folder. Anyvox keeps its files in
; %LOCALAPPDATA%\Anyvox (crates/anyvox-store/src/paths.rs) and the keys in the
; Windows Credential Manager (crates/anyvox-store/src/secrets.rs): ticking
; "delete the application data" must remove them too. Never during an update.

!ifndef ANYVOX_DATA
  !define ANYVOX_DATA "$LOCALAPPDATA\Anyvox"
!endif
!ifndef ANYVOX_CREDENTIAL
  !define ANYVOX_CREDENTIAL "anyvox/gemini-api-key"
!endif

; Wildcards also cover the copies set aside (.bad) and unfinished writes
; (.tmp, .part).
!macro ANYVOX_DELETE_DATA
  Delete "${ANYVOX_DATA}\settings.json*"
  Delete "${ANYVOX_DATA}\usage.json*"
  Delete "${ANYVOX_DATA}\languages.json*"
  Delete "${ANYVOX_DATA}\model.json*"
  Delete "${ANYVOX_DATA}\volume-restore.json*"
  Delete "${ANYVOX_DATA}\windows.json*"
  Delete "${ANYVOX_DATA}\separation\onnxruntime.dll*"
  Delete "${ANYVOX_DATA}\separation\two-voices.onnx*"
  Delete "${ANYVOX_DATA}\separation\voice-prints.onnx*"
  RMDir "${ANYVOX_DATA}\separation"
  Delete "${ANYVOX_DATA}\logs\anyvox*.log"
  RMDir "${ANYVOX_DATA}\logs"
  RMDir "${ANYVOX_DATA}"
  ; 1: CRED_TYPE_GENERIC. A key that does not exist is not an error.
  System::Call 'advapi32::CredDeleteW(w "${ANYVOX_CREDENTIAL}", i 1, i 0)'
  System::Call 'advapi32::CredDeleteW(w "${ANYVOX_CREDENTIAL}-paid", i 1, i 0)'
!macroend

!include /CHARSET=UTF8 "${__FILEDIR__}\vb-cable.nsh"
!include /CHARSET=UTF8 "${__FILEDIR__}\update.nsh"

; Before the final page: the first hook where functions can use what Tauri declares.
!macro NSIS_HOOK_PREFINISHPAGE
  !insertmacro ANYVOX_UPDATE_FUNCTIONS
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro ANYVOX_INSTALL_CABLE
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    !insertmacro ANYVOX_DELETE_DATA
  ${EndIf}
!macroend
