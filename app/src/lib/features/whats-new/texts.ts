// Texty okna s velkými novinkami po aktualizaci.
import { localized } from "$lib/i18n";

/** Název a jedna až dvě věty ke každé novince; klíč je `id` z items.ts. */
type ItemTexts = Record<string, { title: string; text: string }>;

export const tx = localized({
  cs: {
    title: "Co je nového",
    inVersion: (v: string) => `Novinka ve verzi ${v}`,
    /** Počitadlo mezi šipkami. */
    counter: (i: number, n: number) => `${i} z ${n}`,
    newer: "Novější novinka",
    older: "Starší novinka",
    details: "Podrobnosti na webu",
  },
  sk: {
    title: "Čo je nové",
    inVersion: (v) => `Novinka vo verzii ${v}`,
    counter: (i, n) => `${i} z ${n}`,
    newer: "Novšia novinka",
    older: "Staršia novinka",
    details: "Podrobnosti na webe",
  },
  en: {
    title: "What’s new",
    inVersion: (v) => `New in version ${v}`,
    counter: (i, n) => `${i} of ${n}`,
    newer: "Newer feature",
    older: "Older feature",
    details: "Details on the website",
  },
  de: {
    title: "Was ist neu",
    inVersion: (v) => `Neu in Version ${v}`,
    counter: (i, n) => `${i} von ${n}`,
    newer: "Neuere Neuerung",
    older: "Ältere Neuerung",
    details: "Einzelheiten auf der Website",
  },
  pl: {
    title: "Co nowego",
    inVersion: (v) => `Nowość w wersji ${v}`,
    counter: (i, n) => `${i} z ${n}`,
    newer: "Nowsza nowość",
    older: "Starsza nowość",
    details: "Szczegóły na stronie",
  },
  fr: {
    title: "Nouveautés",
    inVersion: (v) => `Nouveau dans la version ${v}`,
    counter: (i, n) => `${i} sur ${n}`,
    newer: "Nouveauté plus récente",
    older: "Nouveauté plus ancienne",
    details: "Détails sur le site",
  },
  pt: {
    title: "Novidades",
    inVersion: (v) => `Novidade da versão ${v}`,
    counter: (i, n) => `${i} de ${n}`,
    newer: "Novidade mais recente",
    older: "Novidade mais antiga",
    details: "Detalhes no site",
  },
});

export const itemTexts = localized<ItemTexts>({
  cs: {
    gallery: {
      title: "Všechny fotky pěkně pohromadě",
      text: "V nabídce Rodokmen → Fotky a soubory najdete velké náhledy seřazené podle let a pod každým jména lidí, ke kterým patří. Stačí napsat jméno a uvidíte všechny fotky i dokumenty toho člověka.",
    },
    print: {
      title: "Tisk uvidíte předem",
      text: "Okno Tisk a export stromu ukáže, kolik listů vyjde, kde se slepí a jak velké bude písmo. Nahoře si zvolíte, jestli chcete tisknout, uložit PDF, nebo obrázek. Náhled stránek má nově i Kniha rodu.",
    },
    coverage: {
      title: "Kolik předků už znáte",
      text: "Tlačítko Pokrytí ve vějíři ukáže plnou barvou předky, které už znáte, světle ty, které ještě hledáte, a šrafovaně místa, kde to dál nejde. Vedle vidíte, kolik jich v každé generaci zbývá.",
    },
    sidebar: {
      title: "Karta a strom jsou teď vlevo",
      text: "Mezi kartou osoby a stromem přepínáte v novém pruhu u levého okraje okna. Znaménkem + si do něj přidáte až pět tlačítek na to, co děláte nejčastěji.",
    },
    evidence: {
      title: "Co je doložené i v dalších stromech",
      text: "Jedním tlačítkem nad stromem uvidíte, k čemu máte zápis z pramene (zeleně), kde znáte jen údaj (žlutě) a co zatím nevíte (šedě). Nově i u rodiny, příbuzenstva a potomků.",
    },
  },
  sk: {
    gallery: {
      title: "Všetky fotky pekne pohromade",
      text: "V ponuke Rodokmeň → Fotky a súbory nájdete veľké náhľady zoradené podľa rokov a pod každým mená ľudí, ku ktorým patria. Stačí napísať meno a uvidíte všetky fotky aj dokumenty toho človeka.",
    },
    print: {
      title: "Tlač uvidíte vopred",
      text: "Okno Tlač a export stromu ukáže, koľko listov vyjde, kde sa zlepia a aké veľké bude písmo. Hore si zvolíte, či chcete tlačiť, uložiť PDF alebo obrázok. Náhľad strán má po novom aj Kniha rodu.",
    },
    coverage: {
      title: "Koľko predkov už poznáte",
      text: "Tlačidlo Pokrytie vo vejári ukáže plnou farbou predkov, ktorých už poznáte, svetlo tých, ktorých ešte hľadáte, a šrafovane miesta, kde to ďalej nejde. Vedľa vidíte, koľko ich v každej generácii zostáva.",
    },
    sidebar: {
      title: "Karta a strom sú teraz vľavo",
      text: "Medzi kartou osoby a stromom prepínate v novom pruhu pri ľavom okraji okna. Znamienkom + si doň pridáte až päť tlačidiel na to, čo robíte najčastejšie.",
    },
    evidence: {
      title: "Čo je doložené aj v ďalších stromoch",
      text: "Jedným tlačidlom nad stromom uvidíte, k čomu máte zápis z prameňa (zeleno), kde poznáte len údaj (žlto) a čo zatiaľ neviete (sivo). Po novom aj pri rodine, príbuzenstve a potomkoch.",
    },
  },
  en: {
    gallery: {
      title: "All your photos in one place",
      text: "Tree → Photos and files now shows large previews arranged by year, with the names of the people they belong to underneath. Just type a name to see all of that person’s photos and documents.",
    },
    print: {
      title: "See the print before you print",
      text: "The Print and export the tree window shows how many sheets you will get, where they join and how large the text will be. At the top you choose to print, save a PDF or save an image. The Descendants book now has a page preview too.",
    },
    coverage: {
      title: "How many ancestors you already know",
      text: "The Coverage button in the fan chart shows the ancestors you know in full colour, those still to be found in a pale shade, and hatches the places where the line cannot continue. Next to it you see how many are left in each generation.",
    },
    sidebar: {
      title: "Person and Tree are now on the left",
      text: "Switch between the person and the tree in the new bar at the left edge of the window. Use + to add up to five buttons for the things you do most often.",
    },
    evidence: {
      title: "What is documented, now in more trees",
      text: "One button above the tree shows what you have a source record for (green), where you only know the fact (yellow) and what you don’t know yet (grey). Now also for family, relatives and descendants.",
    },
  },
  de: {
    gallery: {
      title: "Alle Fotos schön beisammen",
      text: "Unter Stammbaum → Fotos und Dateien finden Sie große Vorschaubilder nach Jahren geordnet, darunter die Namen der Personen, zu denen sie gehören. Geben Sie einen Namen ein, und Sie sehen alle Fotos und Dokumente dieser Person.",
    },
    print: {
      title: "Den Ausdruck vorab sehen",
      text: "Das Fenster „Baum drucken und exportieren“ zeigt, wie viele Blätter herauskommen, wo sie zusammengeklebt werden und wie groß die Schrift wird. Oben wählen Sie Druck, PDF oder Bild. Eine Seitenvorschau hat jetzt auch das Familienbuch.",
    },
    coverage: {
      title: "Wie viele Vorfahren Sie schon kennen",
      text: "Die Schaltfläche Abdeckung im Fächer zeigt bekannte Vorfahren in voller Farbe, noch gesuchte blass und schraffiert die Stellen, an denen die Linie endet. Daneben sehen Sie, wie viele in jeder Generation noch fehlen.",
    },
    sidebar: {
      title: "Personenblatt und Baum sind jetzt links",
      text: "Zwischen Personenblatt und Baum wechseln Sie in der neuen Leiste am linken Fensterrand. Mit + fügen Sie bis zu fünf Schaltflächen für das hinzu, was Sie am häufigsten tun.",
    },
    evidence: {
      title: "Was belegt ist, jetzt in weiteren Bäumen",
      text: "Eine Schaltfläche über dem Baum zeigt, wozu Sie einen Quelleneintrag haben (grün), wo Sie nur die Angabe kennen (gelb) und was noch unbekannt ist (grau). Jetzt auch bei Familie, Verwandtschaft und Nachkommen.",
    },
  },
  pl: {
    gallery: {
      title: "Wszystkie zdjęcia w jednym miejscu",
      text: "W menu Drzewo → Zdjęcia i pliki znajdziesz duże podglądy ułożone według lat, a pod każdym imiona i nazwiska osób, których dotyczy. Wystarczy wpisać nazwisko, aby zobaczyć wszystkie zdjęcia i dokumenty tej osoby.",
    },
    print: {
      title: "Wydruk widać z góry",
      text: "Okno Druk i eksport drzewa pokazuje, ile wyjdzie arkuszy, gdzie się je skleja i jak duże będzie pismo. U góry wybierasz, czy chcesz drukować, zapisać PDF, czy obraz. Podgląd stron ma teraz także Księga rodu.",
    },
    coverage: {
      title: "Ilu przodków już znasz",
      text: "Przycisk Pokrycie w wachlarzu pokazuje pełnym kolorem przodków, których już znasz, jasno tych, których jeszcze szukasz, a kreskowaniem miejsca, gdzie dalej się nie da. Obok widać, ilu brakuje w każdym pokoleniu.",
    },
    sidebar: {
      title: "Karta i drzewo są teraz po lewej",
      text: "Między kartą osoby a drzewem przełączasz się na nowym pasku przy lewej krawędzi okna. Znakiem + dodasz do niego do pięciu przycisków do tego, co robisz najczęściej.",
    },
    evidence: {
      title: "Co jest udokumentowane, także w innych drzewach",
      text: "Jeden przycisk nad drzewem pokazuje, do czego masz zapis ze źródła (zielony), gdzie znasz tylko dane (żółty), a czego jeszcze nie wiesz (szary). Teraz także dla rodziny, krewnych i potomków.",
    },
  },
  fr: {
    gallery: {
      title: "Toutes vos photos réunies",
      text: "Le menu Arbre → Photos et fichiers présente de grands aperçus classés par année, avec dessous le nom des personnes concernées. Tapez un nom pour voir toutes les photos et tous les documents de cette personne.",
    },
    print: {
      title: "Voyez le résultat avant d’imprimer",
      text: "La fenêtre Impression et export de l’arbre montre le nombre de feuilles, l’endroit où les assembler et la taille du texte. En haut, choisissez d’imprimer ou d’enregistrer un PDF ou une image. Le livre de descendance a désormais aussi un aperçu des pages.",
    },
    coverage: {
      title: "Combien d’ancêtres vous connaissez déjà",
      text: "Le bouton Couverture de l’éventail montre en couleur vive les ancêtres connus, en clair ceux qui restent à trouver et en hachuré les lignées sans suite. À côté, vous voyez combien il en manque à chaque génération.",
    },
    sidebar: {
      title: "La fiche et l’arbre sont maintenant à gauche",
      text: "Passez de la fiche individuelle à l’arbre dans la nouvelle barre au bord gauche de la fenêtre. Avec +, ajoutez-y jusqu’à cinq boutons pour ce que vous faites le plus souvent.",
    },
    evidence: {
      title: "Ce qui est prouvé, dans d’autres arbres aussi",
      text: "Un bouton au-dessus de l’arbre montre ce qui est attesté par un acte (vert), ce dont vous n’avez que la donnée (jaune) et ce que vous ignorez encore (gris). Désormais aussi pour la famille, la parenté et les descendants.",
    },
  },
  pt: {
    gallery: {
      title: "Todas as fotografias num só lugar",
      text: "Em Árvore → Fotografias e ficheiros encontra grandes miniaturas ordenadas por anos e, por baixo de cada uma, os nomes das pessoas a que pertence. Basta escrever um nome para ver todas as fotografias e documentos dessa pessoa.",
    },
    print: {
      title: "Veja a impressão antes de imprimir",
      text: "A janela Imprimir e exportar a árvore mostra quantas folhas vão sair, onde se colam e que tamanho terá o texto. No topo escolhe se quer imprimir, guardar um PDF ou uma imagem. O livro de descendentes também já tem pré-visualização das páginas.",
    },
    coverage: {
      title: "Quantos antepassados já conhece",
      text: "O botão Cobertura no leque mostra a cor cheia os antepassados que já conhece, a cor clara os que ainda procura e a tracejado os lugares onde a linha não continua. Ao lado vê quantos faltam em cada geração.",
    },
    sidebar: {
      title: "A ficha e a árvore estão agora à esquerda",
      text: "Alterne entre a ficha da pessoa e a árvore na nova barra na margem esquerda da janela. Com + acrescenta-lhe até cinco botões para o que faz mais vezes.",
    },
    evidence: {
      title: "O que está documentado, agora em mais árvores",
      text: "Um só botão por cima da árvore mostra o que tem registo de uma fonte (verde), onde só conhece o dado (amarelo) e o que ainda não sabe (cinzento). Agora também na família, nos parentes e nos descendentes.",
    },
  },
});
