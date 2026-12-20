// Texty okna Podpořte Atavii.
import { localized } from "$lib/i18n";
import { pluralCs, pluralPl } from "$lib/i18n/plural";

const join = (parts: string[], and: string) =>
  parts.length < 2 ? parts.join("") : `${parts.slice(0, -1).join(", ")} ${and} ${parts[parts.length - 1]}`;

export const tx = localized({
  cs: {
    /** Věta nad prosbou; údaj s nulou se vynechá, bez údajů je text prázdný. */
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} ${pluralCs(months, "měsíc", "měsíce", "měsíců")}`,
        hours && `zhruba ${hours} ${pluralCs(hours, "hodina", "hodiny", "hodin")}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `Atavii používáte už ${join(p, "a")}` : "";
      const made = persons ? `vytvořili jste ${persons} ${pluralCs(persons, "osobu", "osoby", "osob")}` : "";
      return head && made ? `${head}, ${made}.` : head ? `${head}.` : made ? `Vytvořili jste v Atavii ${persons} ${pluralCs(persons, "osobu", "osoby", "osob")}.` : "";
    },
    menu: "Podpořte Atavii",
    menuTitle: "Jak můžete program podpořit",
    title: "Podpořte Atavii",
    question: "Líbí se vám program Atavia? Chtěli byste ho podpořit?",
    /** Osobní slova autora, v první osobě: kolik práce je za programem. */
    text: "Za programem jsou stovky hodin práce ve volném čase: programování, testování i odpovědi na vaše dotazy. Šířím ho zdarma.",
    /** Vlastní náklady autora. */
    costs: "Z vlastních peněz platím i web, počítače pro vývoj a testování na Windows, macOS a Linuxu, předplatné asistence umělé inteligence, která dnes také není zadarmo, a další náklady spojené s programem.",
    /** Příspěvek je dar, za který dárce nic nedostává. */
    gift: "Pokud vám Atavia pomáhá, budu rád za dobrovolný příspěvek libovolné výše. Je to dar bez nároku na protiplnění: program funguje stejně i bez něj.",
    qrAlt: "QR kód pro platbu",
    qrHint: "Naskenujte v mobilní aplikaci své banky (QR Platba).",
    qrHintEur: "Evropské banky: naskenujte v bankovní aplikaci (QR kód SEPA).",
    currency: "Měna",
    amount: "Částka",
    anyAmount: "Jiná částka",
    czk: (n: number) => `${n.toLocaleString("cs")} Kč`,
    eur: (n: number) => `${n.toLocaleString("cs")} €`,
    account: "Číslo účtu",
    /** Jméno majitele účtu u platby v eurech. */
    beneficiary: "Příjemce",
    /** Popisek pole se zprávou pro příjemce platby. */
    message: "Zpráva pro příjemce",
    recommend: "Pomůže i to, když program doporučíte dalším rodopiscům nebo napíšete, co nefunguje a co vám chybí.",
    /** Před e-mailovou adresou. */
    writeTo: "Napište prosím na",
    /** Za e-mailovou adresou. */
    thanks: ", děkuji!",
    feedback: "Zpětná vazba na webu",
  },
  sk: {
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} ${pluralCs(months, "mesiac", "mesiace", "mesiacov")}`,
        hours && `zhruba ${hours} ${pluralCs(hours, "hodinu", "hodiny", "hodín")}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `Ataviu používate už ${join(p, "a")}` : "";
      const made = persons ? `vytvorili ste ${persons} ${pluralCs(persons, "osobu", "osoby", "osôb")}` : "";
      return head && made ? `${head}, ${made}.` : head ? `${head}.` : made ? `Vytvorili ste v Atavii ${persons} ${pluralCs(persons, "osobu", "osoby", "osôb")}.` : "";
    },
    menu: "Podporte Ataviu",
    menuTitle: "Ako môžete program podporiť",
    title: "Podporte Ataviu",
    question: "Páči sa vám program Atavia? Chceli by ste ho podporiť?",
    text: "Za programom sú stovky hodín práce vo voľnom čase: programovanie, testovanie aj odpovede na vaše otázky. Šírim ho zadarmo.",
    costs: "Z vlastných peňazí platím aj web, počítače na vývoj a testovanie na Windows, macOS a Linuxe, predplatné asistencie umelej inteligencie, ktorá dnes tiež nie je zadarmo, a ďalšie náklady spojené s programom.",
    gift: "Ak vám Atavia pomáha, budem rád za dobrovoľný príspevok ľubovoľnej výšky. Je to dar bez nároku na protiplnenie: program funguje rovnako aj bez neho.",
    qrAlt: "QR kód na platbu",
    qrHint: "České banky: naskenujte v bankovej aplikácii (QR Platba). Zo Slovenska a zo zahraničia použite IBAN.",
    qrHintEur: "Naskenujte v bankovej aplikácii (QR kód SEPA) alebo použite IBAN.",
    currency: "Mena",
    amount: "Suma",
    anyAmount: "Iná suma",
    czk: (n: number) => `${n.toLocaleString("sk")} Kč`,
    eur: (n: number) => `${n.toLocaleString("sk")} €`,
    account: "Číslo účtu",
    beneficiary: "Príjemca",
    message: "Správa pre prijímateľa",
    recommend: "Pomôže aj to, keď program odporučíte ďalším rodopiscom alebo napíšete, čo nefunguje a čo vám chýba.",
    writeTo: "Napíšte, prosím, na",
    thanks: ", ďakujem!",
    feedback: "Spätná väzba na webe",
  },
  en: {
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} ${months === 1 ? "month" : "months"}`,
        hours && `about ${hours} ${hours === 1 ? "hour" : "hours"}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `You have been using Atavia for ${join(p, "and")}` : "";
      const made = persons ? `you have created ${persons} ${persons === 1 ? "person" : "people"}` : "";
      return head && made ? `${head}, ${made}.` : head ? `${head}.` : made ? `You have created ${persons} ${persons === 1 ? "person" : "people"} in Atavia.` : "";
    },
    menu: "Support Atavia",
    menuTitle: "How you can support the program",
    title: "Support Atavia",
    question: "Do you like Atavia? Would you like to support it?",
    text: "Hundreds of hours of my free time have gone into this program: coding, testing and answering your questions. I give it away for free.",
    costs: "Out of my own pocket I also pay for the website, the computers used to develop and test it on Windows, macOS and Linux, an AI assistant subscription (these days that isn’t free either) and other costs.",
    gift: "If Atavia helps you, I would be glad of a voluntary donation of any amount. It is a gift with nothing expected in return: the program works just the same without it.",
    qrAlt: "QR code for the payment",
    qrHint: "Czech banks: scan with your banking app (QR Platba). From abroad, use the IBAN.",
    qrHintEur: "Banks in the euro area: scan with your banking app (SEPA QR code).",
    currency: "Currency",
    amount: "Amount",
    anyAmount: "Other amount",
    czk: (n: number) => `CZK ${n.toLocaleString("en")}`,
    eur: (n: number) => `€${n.toLocaleString("en")}`,
    account: "Account number",
    beneficiary: "Beneficiary",
    message: "Payment reference",
    recommend: "It also helps if you recommend the program to other family historians, or let me know what doesn't work and what you are missing.",
    writeTo: "Please write to",
    thanks: ". Thank you!",
    feedback: "Feedback on the website",
  },
  de: {
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} ${months === 1 ? "Monat" : "Monaten"}`,
        hours && `etwa ${hours} ${hours === 1 ? "Stunde" : "Stunden"}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `Sie nutzen Atavia schon seit ${join(p, "und")}` : "";
      const made = persons ? `Sie haben ${persons} ${persons === 1 ? "Person" : "Personen"} angelegt` : "";
      return head && made ? `${head}, ${made.replace(/^S/, "s")}.` : head ? `${head}.` : made ? `${made}.` : "";
    },
    menu: "Atavia unterstützen",
    menuTitle: "Wie Sie das Programm unterstützen können",
    title: "Atavia unterstützen",
    question: "Gefällt Ihnen Atavia? Möchten Sie das Programm unterstützen?",
    text: "In diesem Programm stecken Hunderte Stunden meiner Freizeit: Programmierung, Tests und Antworten auf Ihre Fragen. Ich gebe es kostenlos weiter.",
    costs: "Aus eigener Tasche bezahle ich auch die Webseite, die Rechner für Entwicklung und Tests unter Windows, macOS und Linux, ein Abo für KI-Unterstützung, die heute ebenfalls nicht kostenlos ist, sowie weitere Kosten.",
    gift: "Wenn Ihnen Atavia hilft, freue ich mich über eine freiwillige Spende in beliebiger Höhe. Es ist eine Schenkung ohne Gegenleistung: Das Programm funktioniert auch ohne sie genauso.",
    qrAlt: "QR-Code für die Zahlung",
    qrHint: "Tschechische Banken: mit der Banking-App scannen (QR Platba). Aus dem Ausland bitte per IBAN.",
    qrHintEur: "Mit der Banking-App scannen (GiroCode / SEPA-QR-Code).",
    currency: "Währung",
    amount: "Betrag",
    anyAmount: "Anderer Betrag",
    czk: (n: number) => `${n.toLocaleString("de")} CZK`,
    eur: (n: number) => `${n.toLocaleString("de")} €`,
    account: "Kontonummer",
    beneficiary: "Empfänger",
    message: "Verwendungszweck",
    recommend: "Es hilft auch, wenn Sie das Programm anderen Familienforschern empfehlen oder schreiben, was nicht funktioniert und was Ihnen fehlt.",
    writeTo: "Schreiben Sie bitte an",
    thanks: ", vielen Dank!",
    feedback: "Rückmeldung auf der Webseite",
  },
  fr: {
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} mois`,
        hours && `environ ${hours} ${hours === 1 ? "heure" : "heures"}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `Vous utilisez Atavia depuis ${join(p, "et")}` : "";
      const made = persons ? `vous avez créé ${persons} ${persons === 1 ? "personne" : "personnes"}` : "";
      return head && made ? `${head}, ${made}.` : head ? `${head}.` : made ? `Vous avez créé ${persons} ${persons === 1 ? "personne" : "personnes"} dans Atavia.` : "";
    },
    menu: "Soutenir Atavia",
    menuTitle: "Comment soutenir le programme",
    title: "Soutenir Atavia",
    question: "Atavia vous plaît ? Vous aimeriez la soutenir ?",
    text: "Ce programme représente des centaines d’heures de mon temps libre : programmation, tests et réponses à vos questions. Je le diffuse gratuitement.",
    costs: "Je paie aussi de ma poche le site web, les ordinateurs pour le développement et les tests sous Windows, macOS et Linux, un abonnement à un assistant d’intelligence artificielle, qui n’est pas gratuit non plus, ainsi que d’autres frais.",
    gift: "Si Atavia vous est utile, un don volontaire du montant de votre choix me ferait très plaisir. C’est un don sans contrepartie : le programme fonctionne exactement de la même façon sans lui.",
    qrAlt: "Code QR pour le paiement",
    qrHint: "Banques tchèques : scannez avec votre application bancaire (QR Platba). Depuis l’étranger, utilisez l’IBAN.",
    qrHintEur: "Scannez avec votre application bancaire (code QR SEPA).",
    currency: "Devise",
    amount: "Montant",
    anyAmount: "Autre montant",
    czk: (n: number) => `${n.toLocaleString("fr")} CZK`,
    eur: (n: number) => `${n.toLocaleString("fr")} €`,
    account: "Numéro de compte",
    beneficiary: "Bénéficiaire",
    message: "Libellé du virement",
    recommend: "Vous aidez aussi en recommandant le programme à d’autres généalogistes ou en écrivant ce qui ne fonctionne pas et ce qui vous manque.",
    writeTo: "Écrivez-moi à",
    thanks: ", merci !",
    feedback: "Vos remarques sur le site web",
  },
  pl: {
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} ${pluralPl(months, "miesiąc", "miesiące", "miesięcy")}`,
        hours && `około ${hours} ${pluralPl(hours, "godzinę", "godziny", "godzin")}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `Z Atavii korzystasz już ${join(p, "i")}` : "";
      const made = persons ? `dodano ${persons} ${pluralPl(persons, "osobę", "osoby", "osób")}` : "";
      return head && made ? `${head}, ${made}.` : head ? `${head}.` : made ? `W Atavii dodano już ${persons} ${pluralPl(persons, "osobę", "osoby", "osób")}.` : "";
    },
    menu: "Wesprzyj Atavię",
    menuTitle: "Jak można wesprzeć program",
    title: "Wesprzyj Atavię",
    question: "Podoba ci się program Atavia? Chcesz go wesprzeć?",
    text: "W ten program włożyłem setki godzin wolnego czasu: programowanie, testowanie i odpowiedzi na pytania. Udostępniam go bezpłatnie.",
    costs: "Z własnej kieszeni opłacam też stronę internetową, komputery do rozwoju i testów na Windows, macOS i Linuksie, abonament asystenta AI, który dziś też nie jest darmowy, oraz inne koszty.",
    gift: "Jeśli Atavia ci pomaga, ucieszy mnie dobrowolna wpłata w dowolnej wysokości. To darowizna bez żadnego świadczenia w zamian: program działa tak samo także bez niej.",
    qrAlt: "Kod QR do płatności",
    qrHint: "Czeskie banki: zeskanuj w aplikacji bankowej (QR Platba). Z zagranicy użyj numeru IBAN.",
    qrHintEur: "Banki w strefie euro: zeskanuj w aplikacji bankowej (kod QR SEPA).",
    currency: "Waluta",
    amount: "Kwota",
    anyAmount: "Inna kwota",
    czk: (n: number) => `${n.toLocaleString("pl")} CZK`,
    eur: (n: number) => `${n.toLocaleString("pl")} €`,
    account: "Numer konta",
    beneficiary: "Odbiorca",
    message: "Tytuł przelewu",
    recommend: "Pomoże też, jeśli polecisz program innym genealogom albo napiszesz, co nie działa i czego ci brakuje.",
    writeTo: "Napisz proszę na adres",
    thanks: ", dziękuję!",
    feedback: "Opinie na stronie internetowej",
  },
  pt: {
    usage: (months: number, hours: number, persons: number) => {
      const p = [
        months && `${months} ${months === 1 ? "mês" : "meses"}`,
        hours && `cerca de ${hours} ${hours === 1 ? "hora" : "horas"}`,
      ].filter(Boolean) as string[];
      const head = p.length ? `Usa o Atavia há ${join(p, "e")}` : "";
      const made = persons ? `criou ${persons} ${persons === 1 ? "pessoa" : "pessoas"}` : "";
      return head && made ? `${head}, ${made}.` : head ? `${head}.` : made ? `Criou ${persons} ${persons === 1 ? "pessoa" : "pessoas"} no Atavia.` : "";
    },
    menu: "Apoie a Atavia",
    menuTitle: "Como pode apoiar o programa",
    title: "Apoie a Atavia",
    question: "Gosta do programa Atavia? Gostaria de o apoiar?",
    text: "Este programa representa centenas de horas do meu tempo livre: programação, testes e respostas às suas perguntas. Distribuo-o gratuitamente.",
    costs: "Também pago do meu bolso o site, os computadores para desenvolvimento e testes em Windows, macOS e Linux, uma assinatura de assistência de inteligência artificial, que hoje também não é gratuita, e outras despesas.",
    gift: "Se a Atavia lhe é útil, ficarei contente com um donativo voluntário de qualquer valor. É uma doação sem qualquer contrapartida: o programa funciona da mesma forma sem ela.",
    qrAlt: "Código QR para o pagamento",
    qrHint: "Bancos checos: leia com a aplicação do banco (QR Platba). Do estrangeiro, use o IBAN.",
    qrHintEur: "Leia com a aplicação do seu banco (código QR SEPA).",
    currency: "Moeda",
    amount: "Valor",
    anyAmount: "Outro valor",
    czk: (n: number) => `${n.toLocaleString("pt")} CZK`,
    eur: (n: number) => `${n.toLocaleString("pt")} €`,
    account: "Número de conta",
    beneficiary: "Beneficiário",
    message: "Descritivo da transferência",
    recommend: "Também ajuda recomendar o programa a outros genealogistas ou escrever-me o que não funciona e o que lhe falta.",
    writeTo: "Escreva, por favor, para",
    thanks: ". Obrigado!",
    feedback: "Comentários no site",
  },
});
