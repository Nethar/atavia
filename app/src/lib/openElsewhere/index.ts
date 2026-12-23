// Upozornění před otevřením rodokmenu, který je právě otevřený na jiném počítači
// (značka „Rodokmen.atavia.otevreno“, src-tauri/src/features/open_marker.rs).
import { invoke } from "@tauri-apps/api/core";
import { chooseScope } from "$lib/scopeQuestion.svelte";
import { tx } from "./texts";

interface OpenElsewhere {
  computer: string;
  minutes: number;
}

/**
 * Vrátí true, když se má rodokmen otevřít (není otevřený jinde, nebo uživatel chce přesto).
 * U zamčeného rodokmenu se neptá, dokud ho uživatel nechce odemknout (`editing`).
 */
export async function confirmOpenElsewhere(path: string, editing = false): Promise<boolean> {
  const other = await invoke<OpenElsewhere | null>("tree_open_elsewhere", { path, editing }).catch(() => null);
  if (!other) return true;
  const choice = await chooseScope({
    title: tx().title,
    text: tx().text(other.computer, other.minutes),
    options: [{ label: tx().openAnyway }],
  });
  return choice === 0;
}
