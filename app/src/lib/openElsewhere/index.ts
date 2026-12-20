// Upozornění před otevřením rodokmenu, který je právě otevřený na jiném počítači
// (značka „Rodokmen.atavia.otevreno“, src-tauri/src/features/open_marker.rs).
import { invoke } from "@tauri-apps/api/core";
import { chooseScope } from "$lib/scopeQuestion.svelte";
import { tx } from "./texts";

interface OpenElsewhere {
  computer: string;
  minutes: number;
}

/** Vrátí true, když se má rodokmen otevřít (není otevřený jinde, nebo uživatel chce přesto). */
export async function confirmOpenElsewhere(path: string): Promise<boolean> {
  const other = await invoke<OpenElsewhere | null>("tree_open_elsewhere", { path }).catch(() => null);
  if (!other) return true;
  const choice = await chooseScope({
    title: tx().title,
    text: tx().text(other.computer, other.minutes),
    options: [{ label: tx().openAnyway }],
  });
  return choice === 0;
}
