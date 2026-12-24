// „Kopírovat celý strom“ a „Kopírovat výřez…“ v nabídce pravého tlačítka na ploše stromu
// a vějíře: obrázek do schránky, nakreslený znovu z dat jako při tisku (bílé pozadí, ostré
// písmo), ne snímek obrazovky. Na přiblížení proto nezáleží.
import { invoke } from "@tauri-apps/api/core";
import { announce } from "$lib/features/media/photoCopy.svelte";
import { imageScale } from "./size";
import { tx } from "./texts";

/** Údaje v boxu stromu mají na obrazovce písmo 12 bodů. */
const TREE_TEXT = 12;

let busy = false;

/** Zkopíruje SVG jako obrázek; `text` je nejmenší písmo v něm (body obrazovky). */
export async function copyImage(svg: () => string, text = TREE_TEXT) {
  // druhé kopírování během prvního by jen zdvojnásobilo spotřebu paměti
  if (busy) return;
  busy = true;
  announce(tx().copying, true);
  let readable = true;
  const png = async () => {
    // nejdřív ať se ukáže oznámení, příprava velkého stromu chvíli trvá
    await new Promise((r) => setTimeout(r, 30));
    const source = svg();
    const [, w, h] = /width="(\d+)" height="(\d+)"/.exec(source)!;
    const size = imageScale(Number(w), Number(h), text);
    readable = size.readable;
    return new Blob([await invoke<ArrayBuffer>("svg_png", { svg: source, scale: size.scale })], { type: "image/png" });
  };
  try {
    // ClipboardItem s příslibem, aby Safari (WebKit) neztratilo oprávnění, než se obrázek připraví
    await navigator.clipboard.write([new ClipboardItem({ "image/png": png() })]);
    announce(readable ? tx().copied : tx().tooLarge);
  } catch {
    announce(tx().failed);
  } finally {
    busy = false;
  }
}
