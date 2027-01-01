// Texty náhledu v okně Tisk a export stromu. Ostatní texty okna jsou v i18n (tree).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    label: "Náhled tisku",
    loading: "Připravuji náhled…",
    failed: "Náhled se nepodařilo připravit, tisk a uložení fungují dál.",
    /** Rozměry v centimetrech. */
    glued: (w: string, h: string) => `Slepené listy budou mít ${w} × ${h} cm, přerušované čáry ukazují spoje.`,
    text: (pt: string) => `Písmo údajů na papíru: asi ${pt} pt.`,
    /** Tlačítko pod volbami obrázku PNG. */
    savePng: "Uložit obrázek…",
  },
  sk: {
    label: "Náhľad tlače",
    loading: "Pripravujem náhľad…",
    failed: "Náhľad sa nepodarilo pripraviť, tlač a uloženie fungujú ďalej.",
    glued: (w: string, h: string) => `Zlepené listy budú mať ${w} × ${h} cm, prerušované čiary ukazujú spoje.`,
    text: (pt: string) => `Písmo údajov na papieri: asi ${pt} pt.`,
    savePng: "Uložiť obrázok…",
  },
  en: {
    label: "Print preview",
    loading: "Preparing the preview…",
    failed: "The preview could not be prepared; printing and saving still work.",
    glued: (w: string, h: string) => `Taped together, the sheets will measure ${w} × ${h} cm; the dashed lines show the joins.`,
    text: (pt: string) => `Text size on paper: about ${pt} pt.`,
    savePng: "Save image…",
  },
  de: {
    label: "Druckvorschau",
    loading: "Vorschau wird vorbereitet…",
    failed: "Die Vorschau konnte nicht erstellt werden, Drucken und Speichern funktionieren weiterhin.",
    glued: (w: string, h: string) => `Zusammengeklebt messen die Blätter ${w} × ${h} cm, die gestrichelten Linien zeigen die Klebestellen.`,
    text: (pt: string) => `Schriftgröße auf dem Papier: etwa ${pt} pt.`,
    savePng: "Bild speichern…",
  },
  pl: {
    label: "Podgląd wydruku",
    loading: "Przygotowywanie podglądu…",
    failed: "Nie udało się przygotować podglądu, drukowanie i zapis działają dalej.",
    glued: (w: string, h: string) => `Sklejone arkusze będą miały ${w} × ${h} cm, linie przerywane pokazują miejsca łączenia.`,
    text: (pt: string) => `Wielkość pisma na papierze: około ${pt} pt.`,
    savePng: "Zapisz obraz…",
  },
  fr: {
    label: "Aperçu avant impression",
    loading: "Préparation de l’aperçu…",
    failed: "L’aperçu n’a pas pu être préparé ; l’impression et l’enregistrement fonctionnent toujours.",
    glued: (w: string, h: string) => `Assemblées, les feuilles mesureront ${w} × ${h} cm ; les pointillés indiquent les raccords.`,
    text: (pt: string) => `Taille du texte sur le papier : environ ${pt} pt.`,
    savePng: "Enregistrer l’image…",
  },
  pt: {
    label: "Pré-visualização da impressão",
    loading: "A preparar a pré-visualização…",
    failed: "Não foi possível preparar a pré-visualização; imprimir e guardar continuam a funcionar.",
    glued: (w: string, h: string) => `Coladas, as folhas medirão ${w} × ${h} cm; as linhas tracejadas mostram as junções.`,
    text: (pt: string) => `Tamanho do texto no papel: cerca de ${pt} pt.`,
    savePng: "Guardar imagem…",
  },
});
