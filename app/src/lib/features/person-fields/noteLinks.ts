// Otevření odkazu z poznámek osoby v prohlížeči.
import { openUrl } from "@tauri-apps/plugin-opener";
import { linkAt } from "$lib/linkify";

export function openLink(url: string) {
  // testy ovládání si adresu jen poznamenají, prohlížeč neotevírají
  const w = window as unknown as { __openedLinks?: string[] };
  if (w.__openedLinks) w.__openedLinks.push(url);
  else openUrl(url).catch((e) => console.error(e));
}

/** Klepnutí s ⌘ (na Windows a Linuxu Ctrl) na adresu přímo v políčku ji otevře. */
export function openLinkAt(e: MouseEvent & { currentTarget: HTMLTextAreaElement }) {
  if (!e.metaKey && !e.ctrlKey) return;
  const url = linkAt(e.currentTarget.value, e.currentTarget.selectionStart);
  if (!url) return;
  e.preventDefault();
  openLink(url);
}
