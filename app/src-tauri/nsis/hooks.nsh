; Háčky instalátoru NSIS (tauri.conf.json → bundle.windows.nsis.installerHooks).

;
; Instalátor běží bez práv správce (installMode „currentUser“). Když uživatel zvolí
; složku, do které nemá právo zapisovat (typicky C:\Program Files), instalace by
; v půlce skončila chybou. Proto se nejdřív zkusí do složky zapsat; když to nejde,
; instalátor se sám spustí znovu s žádostí o práva správce (UAC) se stejnými
; parametry a stejnou složkou. Totéž platí pro tichou aktualizaci instalace, která
; už v takové složce je. Parametr /ELEVATED brání nekonečnému opakování.
!macro ATAVIA_ENSURE_WRITABLE
  ClearErrors
  CreateDirectory "$INSTDIR"
  FileOpen $R0 "$INSTDIR\atavia-zapis.tmp" w
  ${If} ${Errors}
    ${GetOptions} $InstallerArgs "/ELEVATED" $R1
    ${IfNot} ${Errors}
      ; už běžíme jako správce a zapsat stejně nejde
      ${If} $LANGUAGE == 1029
        StrCpy $R2 "Do složky $INSTDIR nelze zapisovat ani s právy správce. Zvolte prosím jinou složku."
      ${ElseIf} $LANGUAGE == 1051
        StrCpy $R2 "Do priečinka $INSTDIR nie je možné zapisovať ani s právami správcu. Zvoľte prosím iný priečinok."
      ${Else}
        StrCpy $R2 "Cannot write to $INSTDIR even with administrator rights. Please choose another folder."
      ${EndIf}
      MessageBox MB_ICONSTOP|MB_OK "$R2" /SD IDOK
      Quit
    ${EndIf}
    ${If} $PassiveMode <> 1
    ${AndIfNot} ${Silent}
      ${If} $LANGUAGE == 1029
        StrCpy $R2 "Do složky $INSTDIR může instalovat jen správce počítače.$\r$\n$\r$\nPokračovat s právy správce? (Ne = ukončit instalaci; pak ji můžete spustit znovu a zvolit jinou složku.)"
      ${ElseIf} $LANGUAGE == 1051
        StrCpy $R2 "Do priečinka $INSTDIR môže inštalovať len správca počítača.$\r$\n$\r$\nPokračovať s právami správcu? (Nie = ukončiť inštaláciu; potom ju môžete spustiť znova a zvoliť iný priečinok.)"
      ${Else}
        StrCpy $R2 "Only an administrator can install into $INSTDIR.$\r$\n$\r$\nContinue with administrator rights? (No = quit; you can then run the installer again and choose another folder.)"
      ${EndIf}
      MessageBox MB_ICONQUESTION|MB_YESNO "$R2" IDYES atavia_elevate
      ; Ne: instalace skončí, nic se nezapsalo
      Quit
    ${EndIf}
    atavia_elevate:
    ; /P: znovu spuštěný instalátor už se na nic neptá a rovnou instaluje
    ${GetOptions} $InstallerArgs "/P" $R1
    ${If} ${Errors}
      StrCpy $InstallerArgs "$InstallerArgs /P"
    ${EndIf}
    ExecShell "runas" "$EXEPATH" "$InstallerArgs /ELEVATED /D=$INSTDIR"
    Quit
  ${EndIf}
  FileClose $R0
  Delete "$INSTDIR\atavia-zapis.tmp"
!macroend

; Program se dřív jmenoval „Ancestry 2“ a instaloval se do složky podle tohoto názvu.
; Instalace nebo aktualizace na Atavia 2 starou instalaci nejdřív tiše odinstaluje
; (soubory, zástupce, záznam v Programech a funkcích), aby v počítači nezůstaly dvě kopie.
; Nastavení, naposledy otevřené rodokmeny ani rodokmeny samotné se tím nemažou:
; nastavení patří identifikátoru programu, který zůstává stejný, a odinstalace
; bez /DELETEAPPDATA data programu nechá.
; Běží před zápisem přípon souborů, takže přípony pak zaregistruje už nová instalace.
; 32bitová instalačka (…_x86-setup.exe) je pro starší počítače s 32bitovými Windows 10.
; Na 64bitových Windows by sice běžela, ale aktualizace by dál dostávala 32bitovou verzi,
; proto instalátor upozorní a doporučí 64bitovou (jen při ruční instalaci, ne při aktualizaci).
!macro ATAVIA_WARN_X86_ON_X64
  !if "${ARCH}" == "x86"
    ${If} ${RunningX64}
    ${AndIf} $PassiveMode <> 1
    ${AndIfNot} ${Silent}
      ${If} $LANGUAGE == 1029
        StrCpy $R2 "Tento počítač má 64bitové Windows, ale tato instalace je určená pro starší 32bitové Windows.$\r$\n$\r$\nDoporučujeme stáhnout z atavia.nethar.cz hlavní verzi (tlačítko Stáhnout pro Windows).$\r$\n$\r$\nPřesto pokračovat s 32bitovou verzí?"
      ${ElseIf} $LANGUAGE == 1051
        StrCpy $R2 "Tento počítač má 64-bitový Windows, ale táto inštalácia je určená pre staršie 32-bitové Windows.$\r$\n$\r$\nOdporúčame stiahnuť z atavia.nethar.cz hlavnú verziu (tlačidlo Stáhnout pro Windows).$\r$\n$\r$\nNapriek tomu pokračovať s 32-bitovou verziou?"
      ${Else}
        StrCpy $R2 "This computer runs 64-bit Windows, but this installer is meant for older 32-bit Windows.$\r$\n$\r$\nWe recommend downloading the main version from atavia.nethar.cz.$\r$\n$\r$\nContinue with the 32-bit version anyway?"
      ${EndIf}
      MessageBox MB_ICONEXCLAMATION|MB_YESNO|MB_DEFBUTTON2 "$R2" IDYES atavia_x86_ok
      Quit
      atavia_x86_ok:
    ${EndIf}
  !endif
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ATAVIA_WARN_X86_ON_X64
  !insertmacro ATAVIA_ENSURE_WRITABLE
  ReadRegStr $R1 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ancestry 2" "InstallLocation"
  ${If} $R1 != ""
    ; cesta je uložená v uvozovkách
    StrCpy $R2 $R1 1
    ${If} $R2 == '"'
      StrCpy $R1 $R1 -1 1
    ${EndIf}
    ${If} $R1 != $INSTDIR
    ${AndIf} ${FileExists} "$R1\uninstall.exe"
      ExecWait '"$R1\uninstall.exe" /S _?=$R1'
      Delete "$R1\uninstall.exe"
      RMDir "$R1"
    ${EndIf}
  ${EndIf}
!macroend
