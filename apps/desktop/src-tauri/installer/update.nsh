; Installing over an older Anyvox is an update, not a new installation.
;
; Tauri's reinstall page offers, already ticked, to uninstall the old version
; first. For an older version, the welcome page announces the update instead,
; and its button goes straight to the installation, in the same folder. The same
; or a newer version still gets Tauri's page and its choices.

!define ANYVOX_UPDATE_TITLE_FR "Mise à jour d'Anyvox"
!define ANYVOX_UPDATE_TITLE_EN "Update Anyvox"
!define ANYVOX_UPDATE_TEXT_FR "Anyvox $ExistingVersion est installé. Il va passer à la version ${VERSION}.$\r$\n$\r$\nTes réglages et ta clé Gemini sont conservés."
!define ANYVOX_UPDATE_TEXT_EN "Anyvox $ExistingVersion is installed. It will be updated to version ${VERSION}.$\r$\n$\r$\nYour settings and your Gemini key are kept."
!define ANYVOX_UPDATE_BUTTON_FR "&Mettre à jour"
!define ANYVOX_UPDATE_BUTTON_EN "&Update"

; From the welcome page to the installation page, over the pages of Tauri's
; installer.nsi: reinstall, folder, start menu. To check when Tauri is updated.
!define ANYVOX_PAGES_TO_INSTALLATION 4

; 1 when an older version is installed.
Var AnyvoxUpdating
Var AnyvoxWelcomeTitle
Var AnyvoxWelcomeText

; The welcome page is the first one after this file: these apply to it alone.
!define MUI_WELCOMEPAGE_TITLE "$AnyvoxWelcomeTitle"
!define MUI_WELCOMEPAGE_TEXT "$AnyvoxWelcomeText"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW AnyvoxWelcomeShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE AnyvoxWelcomeLeave
!define MUI_CUSTOMFUNCTION_GUIINIT AnyvoxDetectUpdate

; Inserted once Tauri has declared its variables, keys and plugins.
!macro ANYVOX_UPDATE_FUNCTIONS
  Function AnyvoxDetectUpdate
    StrCpy $AnyvoxUpdating 0
    StrCpy $AnyvoxWelcomeTitle "$(MUI_TEXT_WELCOME_INFO_TITLE)"
    StrCpy $AnyvoxWelcomeText "$(MUI_TEXT_WELCOME_INFO_TEXT)"

    ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $ExistingVersion == ""
      Return
    ${EndIf}
    nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion
    Pop $VersionCompareResult
    ${If} $VersionCompareResult <> 1
      Return
    ${EndIf}

    StrCpy $AnyvoxUpdating 1
    ; 1036: French.
    ${If} $LANGUAGE = 1036
      StrCpy $AnyvoxWelcomeTitle "${ANYVOX_UPDATE_TITLE_FR}"
      StrCpy $AnyvoxWelcomeText "${ANYVOX_UPDATE_TEXT_FR}"
    ${Else}
      StrCpy $AnyvoxWelcomeTitle "${ANYVOX_UPDATE_TITLE_EN}"
      StrCpy $AnyvoxWelcomeText "${ANYVOX_UPDATE_TEXT_EN}"
    ${EndIf}
  FunctionEnd

  Function AnyvoxWelcomeShow
    ${If} $AnyvoxUpdating = 1
      Push $0
      GetDlgItem $0 $HWNDPARENT 1
      ${If} $LANGUAGE = 1036
        SendMessage $0 ${WM_SETTEXT} 0 "STR:${ANYVOX_UPDATE_BUTTON_FR}"
      ${Else}
        SendMessage $0 ${WM_SETTEXT} 0 "STR:${ANYVOX_UPDATE_BUTTON_EN}"
      ${EndIf}
      Pop $0
    ${EndIf}
  FunctionEnd

  Function AnyvoxWelcomeLeave
    ${If} $AnyvoxUpdating = 1
      ; 0x408: NSIS's own message to move by a number of pages. Abort cancels
      ; the move by one page the button was making.
      SendMessage $HWNDPARENT 0x408 ${ANYVOX_PAGES_TO_INSTALLATION} 0
      Abort
    ${EndIf}
  FunctionEnd
!macroend
