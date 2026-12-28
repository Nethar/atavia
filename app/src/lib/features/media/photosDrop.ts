// Fotky přetažené z aplikace Fotky na Macu. Okno dostane jen cestu do knihovny Fotek, a když je
// originál v iCloudu nebo upravený, vede k náhledu; správný soubor si převezme jádro programu (features/photos_drop.rs) a tady se na něj počká.
// Každé místo, kam jde pustit soubor, volá `droppedOriginals`, až ví, že soubor patří jemu.
import { invoke } from "@tauri-apps/api/core";
import { isMac } from "$lib/keys";

export interface Dropped {
  paths: string[];
  /** Z aplikace Fotky: soubory jsou dočasné, nejde na ně odkazovat. */
  photos: boolean;
}

// Testy ovládání nemají aplikaci Fotky; výsledek podstrčí přes window.
const hooks = () => globalThis as unknown as { __photosDrop?: Dropped };

const inLibrary = (path: string) => path.includes(".photoslibrary/");

/** Je to jen náhled z knihovny Fotek? (Originály jsou v ní ve složce `originals`.) */
export const isPreview = (path: string) => inLibrary(path) && !path.includes(".photoslibrary/originals/");

/** Originály puštěných souborů. Z iCloudu se můžou nejdřív stahovat, proto `waiting`. */
export async function droppedOriginals(paths: string[], waiting: (on: boolean) => void): Promise<Dropped> {
  const preset = hooks().__photosDrop;
  if (preset) {
    hooks().__photosDrop = undefined;
    return preset;
  }
  if (!isMac || !paths.some(inLibrary)) return { paths, photos: false };
  waiting(true);
  try {
    return await invoke<Dropped>("dropped_originals", { paths });
  } catch {
    return { paths, photos: true };
  } finally {
    waiting(false);
  }
}
