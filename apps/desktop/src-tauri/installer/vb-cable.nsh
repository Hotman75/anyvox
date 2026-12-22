; The virtual cable, at the end of a first installation.
;
; Only when the package of VB-Audio is in this installer and the cable is
; missing: never in a silent installation, nor over an installed Anyvox (an update,
; even by hand: update.nsh sets $AnyvoxUpdating for an older version, Tauri's
; reinstall page fills $ExistingUninstallString for the others), and
; never over an installed cable (it is the user's).
; The installed Anyvox does the work (src/cable_setup/cli.rs): it checks the package, then
; only VB-Audio's program asks for administrator rights. Refused or failed,
; Anyvox stays installed and offers it again. Installed, a restart is offered:
; a question of ours rather than NSIS's reboot flag, whose final page would
; replace the one starting Anyvox and creating the desktop shortcut. "No" is
; the default: a restart closes the user's other programs.

!define ANYVOX_CABLE_FR "Anyvox va maintenant installer VB-CABLE, le câble virtuel qui porte ta voix traduite dans tes appels.$\r$\n$\r$\nVB-CABLE est un donationware de VB-Audio : www.vb-cable.com$\r$\n$\r$\nWindows va te demander l'autorisation. Tu peux refuser : Anyvox te le reproposera."
!define ANYVOX_CABLE_EN "Anyvox will now install VB-CABLE, the virtual cable that carries your translated voice into your calls.$\r$\n$\r$\nVB-CABLE is a donationware by VB-Audio: www.vb-cable.com$\r$\n$\r$\nWindows will ask for your permission. You can refuse: Anyvox will offer it again."

!define ANYVOX_RESTART_FR "VB-CABLE est installé. Redémarre ton ordinateur avant ton premier appel : d'ici là, le son de certaines applications peut mal fonctionner.$\r$\n$\r$\nRedémarrer maintenant ? Enregistre d'abord ton travail dans les autres applications."
!define ANYVOX_RESTART_EN "VB-CABLE is installed. Restart your computer before your first call: until then, sound may misbehave in some apps.$\r$\n$\r$\nRestart now? Save your work in your other apps first."

!macro ANYVOX_OFFER_RESTART
  ${If} $LANGUAGE = 1036
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "${ANYVOX_RESTART_FR}" IDNO anyvox_restart_later
  ${Else}
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "${ANYVOX_RESTART_EN}" IDNO anyvox_restart_later
  ${EndIf}
  ; The final page, skipped by the restart, would have created it.
  Call CreateOrUpdateDesktopShortcut
  Reboot
  anyvox_restart_later:
!macroend

!macro ANYVOX_INSTALL_CABLE
  ${IfNot} ${Silent}
  ${AndIf} $UpdateMode <> 1
  ${AndIf} $PassiveMode <> 1
  ${AndIf} $AnyvoxUpdating <> 1
  ${AndIf} $ExistingUninstallString == ""
  ${AndIf} ${FileExists} "$INSTDIR\vb-cable\*.zip"
    Push $0
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --vb-cable-needed' $0
    ${IfNot} ${Errors}
    ${AndIf} $0 = 0
      ; 1036: French. Tauri includes this file before its languages, too early
      ; for a LangString.
      ${If} $LANGUAGE = 1036
        MessageBox MB_OK|MB_ICONINFORMATION "${ANYVOX_CABLE_FR}"
      ${Else}
        MessageBox MB_OK|MB_ICONINFORMATION "${ANYVOX_CABLE_EN}"
      ${EndIf}
      ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --vb-cable-install $HWNDPARENT' $0
      ${IfNot} ${Errors}
      ${AndIf} $0 = 0
        !insertmacro ANYVOX_OFFER_RESTART
      ${EndIf}
    ${EndIf}
    ClearErrors
    Pop $0
  ${EndIf}
!macroend
