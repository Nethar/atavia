// Texty okna „Heslo k rodokmenu“ (čeština je zdroj, ostatní jazyky viz CLAUDE.md, Překlady).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    menu: "Heslo k rodokmenu…",
    menuTitle: "Ochrana rodokmenu heslem: nastavení, změna nebo zrušení hesla",
    title: "Heslo k rodokmenu",
    intro:
      "Rodokmen chráněný heslem je v souboru celý zašifrovaný, včetně fotek a dokumentů. " +
      "Bez hesla ho nikdo neotevře. Zašifrované jsou i jeho automatické zálohy.",
    warning:
      "Zapomenuté heslo nejde nijak obnovit, ani autorem programu. Bez hesla se k rodokmenu " +
      "už nedostanete. Heslo si proto bezpečně poznamenejte.",
    protectedNow: "Rodokmen je chráněný heslem.",
    unprotectedNow: "Rodokmen zatím heslem chráněný není.",
    current: "Současné heslo",
    newPassword: "Nové heslo",
    repeat: "Nové heslo znovu",
    set: "Nastavit heslo",
    change: "Změnit heslo",
    remove: "Zrušit heslo",
    close: "Zavřít",
    cancel: "Zrušit",
    mismatch: "Hesla se neshodují.",
    empty: "Zadejte nové heslo.",
    short: "Heslo je velmi krátké. Doporučujeme aspoň 8 znaků.",
    wrongCurrent: "Současné heslo není správné.",
    doneSet: "Rodokmen je teď chráněný heslem.",
    doneChanged: "Heslo k rodokmenu je změněné.",
    doneRemoved: "Heslo k rodokmenu je zrušené.",
    confirmRemove:
      "Opravdu zrušit heslo? Rodokmen i jeho zálohy pak bude moci otevřít kdokoli, kdo má soubor.",
  },
  sk: {
    menu: "Heslo k rodokmeňu…",
    menuTitle: "Ochrana rodokmeňa heslom: nastavenie, zmena alebo zrušenie hesla",
    title: "Heslo k rodokmeňu",
    intro:
      "Rodokmeň chránený heslom je v súbore celý zašifrovaný, vrátane fotiek a dokumentov. " +
      "Bez hesla ho nikto neotvorí. Zašifrované sú aj jeho automatické zálohy.",
    warning:
      "Zabudnuté heslo sa nedá nijako obnoviť, ani autorom programu. Bez hesla sa k rodokmeňu " +
      "už nedostanete. Heslo si preto bezpečne poznačte.",
    protectedNow: "Rodokmeň je chránený heslom.",
    unprotectedNow: "Rodokmeň zatiaľ nie je chránený heslom.",
    current: "Súčasné heslo",
    newPassword: "Nové heslo",
    repeat: "Nové heslo znova",
    set: "Nastaviť heslo",
    change: "Zmeniť heslo",
    remove: "Zrušiť heslo",
    close: "Zavrieť",
    cancel: "Zrušiť",
    mismatch: "Heslá sa nezhodujú.",
    empty: "Zadajte nové heslo.",
    short: "Heslo je veľmi krátke. Odporúčame aspoň 8 znakov.",
    wrongCurrent: "Súčasné heslo nie je správne.",
    doneSet: "Rodokmeň je teraz chránený heslom.",
    doneChanged: "Heslo k rodokmeňu je zmenené.",
    doneRemoved: "Heslo k rodokmeňu je zrušené.",
    confirmRemove:
      "Naozaj zrušiť heslo? Rodokmeň aj jeho zálohy potom bude môcť otvoriť ktokoľvek, kto má súbor.",
  },
  en: {
    menu: "Family tree password…",
    menuTitle: "Protect the family tree with a password: set, change or remove it",
    title: "Family tree password",
    intro:
      "A password-protected family tree is fully encrypted in its file, photos and documents included. " +
      "Nobody can open it without the password. Its automatic backups are encrypted too.",
    warning:
      "A forgotten password cannot be recovered in any way, not even by the author of the program. " +
      "Without it you will lose access to the family tree, so keep the password somewhere safe.",
    protectedNow: "The family tree is password-protected.",
    unprotectedNow: "The family tree is not password-protected yet.",
    current: "Current password",
    newPassword: "New password",
    repeat: "Repeat new password",
    set: "Set password",
    change: "Change password",
    remove: "Remove password",
    close: "Close",
    cancel: "Cancel",
    mismatch: "The passwords do not match.",
    empty: "Enter a new password.",
    short: "The password is very short. We recommend at least 8 characters.",
    wrongCurrent: "The current password is incorrect.",
    doneSet: "The family tree is now password-protected.",
    doneChanged: "The family tree password has been changed.",
    doneRemoved: "The family tree password has been removed.",
    confirmRemove:
      "Really remove the password? Anyone who has the file will then be able to open the family tree and its backups.",
  },
  de: {
    menu: "Passwort für den Stammbaum…",
    menuTitle: "Stammbaum mit Passwort schützen: Passwort festlegen, ändern oder aufheben",
    title: "Passwort für den Stammbaum",
    intro:
      "Ein passwortgeschützter Stammbaum ist in der Datei vollständig verschlüsselt, einschließlich Fotos und Dokumenten. " +
      "Ohne Passwort kann ihn niemand öffnen. Auch seine automatischen Sicherungen sind verschlüsselt.",
    warning:
      "Ein vergessenes Passwort lässt sich auf keine Weise wiederherstellen, auch nicht durch den Autor des Programms. Ohne Passwort " +
      "kommen Sie nicht mehr an den Stammbaum. Notieren Sie sich das Passwort daher sicher.",
    protectedNow: "Der Stammbaum ist durch ein Passwort geschützt.",
    unprotectedNow: "Der Stammbaum ist noch nicht durch ein Passwort geschützt.",
    current: "Aktuelles Passwort",
    newPassword: "Neues Passwort",
    repeat: "Neues Passwort wiederholen",
    set: "Passwort festlegen",
    change: "Passwort ändern",
    remove: "Passwort aufheben",
    close: "Schließen",
    cancel: "Abbrechen",
    mismatch: "Die Passwörter stimmen nicht überein.",
    empty: "Geben Sie ein neues Passwort ein.",
    short: "Das Passwort ist sehr kurz. Wir empfehlen mindestens 8 Zeichen.",
    wrongCurrent: "Das aktuelle Passwort ist falsch.",
    doneSet: "Der Stammbaum ist jetzt durch ein Passwort geschützt.",
    doneChanged: "Das Passwort für den Stammbaum wurde geändert.",
    doneRemoved: "Das Passwort für den Stammbaum wurde aufgehoben.",
    confirmRemove:
      "Passwort wirklich aufheben? Den Stammbaum und seine Sicherungen kann dann jeder öffnen, der die Datei hat.",
  },
  fr: {
    menu: "Mot de passe de l’arbre…",
    menuTitle: "Protéger l’arbre par un mot de passe : définir, modifier ou supprimer le mot de passe",
    title: "Mot de passe de l’arbre",
    intro:
      "Un arbre protégé par mot de passe est entièrement chiffré dans le fichier, photos et documents compris. " +
      "Personne ne peut l’ouvrir sans le mot de passe. Ses sauvegardes automatiques sont chiffrées elles aussi.",
    warning:
      "Un mot de passe oublié ne peut être récupéré d’aucune façon, pas même par l’auteur du programme. Sans lui, " +
      "vous n’aurez plus accès à l’arbre. Notez-le donc en lieu sûr.",
    protectedNow: "L’arbre est protégé par un mot de passe.",
    unprotectedNow: "L’arbre n’est pas encore protégé par un mot de passe.",
    current: "Mot de passe actuel",
    newPassword: "Nouveau mot de passe",
    repeat: "Confirmer le nouveau mot de passe",
    set: "Définir le mot de passe",
    change: "Modifier le mot de passe",
    remove: "Supprimer le mot de passe",
    close: "Fermer",
    cancel: "Annuler",
    mismatch: "Les mots de passe ne correspondent pas.",
    empty: "Saisissez un nouveau mot de passe.",
    short: "Le mot de passe est très court. Nous recommandons au moins 8 caractères.",
    wrongCurrent: "Le mot de passe actuel est incorrect.",
    doneSet: "L’arbre est maintenant protégé par un mot de passe.",
    doneChanged: "Le mot de passe de l’arbre a été modifié.",
    doneRemoved: "Le mot de passe de l’arbre a été supprimé.",
    confirmRemove:
      "Supprimer vraiment le mot de passe ? L’arbre et ses sauvegardes pourront alors être ouverts par quiconque possède le fichier.",
  },
  pl: {
    menu: "Hasło do drzewa…",
    menuTitle: "Ochrona drzewa hasłem: ustawienie, zmiana lub usunięcie hasła",
    title: "Hasło do drzewa",
    intro:
      "Drzewo chronione hasłem jest w pliku w całości zaszyfrowane, łącznie ze zdjęciami i dokumentami. " +
      "Bez hasła nikt go nie otworzy. Zaszyfrowane są także jego automatyczne kopie zapasowe.",
    warning:
      "Zapomnianego hasła nie da się w żaden sposób odzyskać, nawet przez autora programu. Bez hasła " +
      "nie dostaniesz się już do drzewa. Dlatego zapisz je w bezpiecznym miejscu.",
    protectedNow: "Drzewo jest chronione hasłem.",
    unprotectedNow: "Drzewo nie jest jeszcze chronione hasłem.",
    current: "Obecne hasło",
    newPassword: "Nowe hasło",
    repeat: "Powtórz nowe hasło",
    set: "Ustaw hasło",
    change: "Zmień hasło",
    remove: "Usuń hasło",
    close: "Zamknij",
    cancel: "Anuluj",
    mismatch: "Hasła nie są zgodne.",
    empty: "Wpisz nowe hasło.",
    short: "Hasło jest bardzo krótkie. Zalecamy co najmniej 8 znaków.",
    wrongCurrent: "Obecne hasło jest nieprawidłowe.",
    doneSet: "Drzewo jest teraz chronione hasłem.",
    doneChanged: "Hasło do drzewa zostało zmienione.",
    doneRemoved: "Hasło do drzewa zostało usunięte.",
    confirmRemove: "Czy na pewno usunąć hasło? Drzewo i jego kopie zapasowe będzie mógł wtedy otworzyć każdy, kto ma plik.",
  },
  pt: {
    menu: "Palavra-passe da árvore…",
    menuTitle: "Proteção da árvore com palavra-passe: definir, alterar ou remover",
    title: "Palavra-passe da árvore",
    intro:
      "Uma árvore protegida por palavra-passe fica totalmente cifrada no ficheiro, incluindo fotografias e documentos. " +
      "Ninguém a abre sem a palavra-passe. As cópias de segurança automáticas também ficam cifradas.",
    warning:
      "Uma palavra-passe esquecida não pode ser recuperada de forma nenhuma, nem pelo autor do programa. Sem ela " +
      "deixa de ter acesso à árvore. Guarde-a num local seguro.",
    protectedNow: "A árvore está protegida por palavra-passe.",
    unprotectedNow: "A árvore ainda não está protegida por palavra-passe.",
    current: "Palavra-passe atual",
    newPassword: "Nova palavra-passe",
    repeat: "Repetir a nova palavra-passe",
    set: "Definir palavra-passe",
    change: "Alterar palavra-passe",
    remove: "Remover palavra-passe",
    close: "Fechar",
    cancel: "Cancelar",
    mismatch: "As palavras-passe não coincidem.",
    empty: "Introduza a nova palavra-passe.",
    short: "A palavra-passe é muito curta. Recomendamos pelo menos 8 caracteres.",
    wrongCurrent: "A palavra-passe atual está incorreta.",
    doneSet: "A árvore está agora protegida por palavra-passe.",
    doneChanged: "A palavra-passe da árvore foi alterada.",
    doneRemoved: "A palavra-passe da árvore foi removida.",
    confirmRemove: "Remover mesmo a palavra-passe? Qualquer pessoa que tenha o ficheiro poderá então abrir a árvore e as suas cópias.",
  },
});
