; The virtual cable, at the end of a first installation.
;
; Only when the package of VB-Audio is in this installer and the cable is
; missing: never in a silent installation, nor over an installed Anyvox (an update,
; even by hand; Tauri's reinstall page fills $ExistingUninstallString), and
; never over an installed cable (it is the user's).
; The installed Anyvox does the work (src/cable_setup/cli.rs): it checks the package, then
; only VB-Audio's program asks for administrator rights. Refused or failed,
; Anyvox stays installed and offers it again.

!define ANYVOX_CABLE_FR "Anyvox va maintenant installer VB-CABLE, le câble virtuel qui porte ta voix traduite dans tes appels.$\r$\n$\r$\nVB-CABLE est un donationware de VB-Audio : www.vb-cable.com$\r$\n$\r$\nWindows va te demander l'autorisation. Tu peux refuser : Anyvox te le reproposera. Une fois VB-CABLE installé, redémarre ton ordinateur."
!define ANYVOX_CABLE_EN "Anyvox will now install VB-CABLE, the virtual cable that carries your translated voice into your calls.$\r$\n$\r$\nVB-CABLE is a donationware by VB-Audio: www.vb-cable.com$\r$\n$\r$\nWindows will ask for your permission. You can refuse: Anyvox will offer it again. Once VB-CABLE is installed, restart your computer."

!macro ANYVOX_INSTALL_CABLE
  ${IfNot} ${Silent}
  ${AndIf} $UpdateMode <> 1
  ${AndIf} $PassiveMode <> 1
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
    ${EndIf}
    ClearErrors
    Pop $0
  ${EndIf}
!macroend
