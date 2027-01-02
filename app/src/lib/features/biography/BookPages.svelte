<script lang="ts">
  // Náhled knihy rodu nebo životopisu. Jádro skládá jen začátek knihy, který je potřeba.
  import { invoke } from "@tauri-apps/api/core";
  import PdfPages from "../print-preview/PdfPages.svelte";
  import { tx } from "./texts";
  import type { BookOptions } from "./types";

  let {
    request,
    version = 0,
    refs = false,
  }: {
    request: { person: number | null; options: BookOptions };
    /** Verze rodokmenu: po úpravě se náhled překreslí. */
    version?: number;
    /** Kniha odkazuje na čísla stránek (abecední). */
    refs?: boolean;
  } = $props();

  const load = (from: number, count: number, scale: number) =>
    invoke<ArrayBuffer>("family_book_pages", { ...request, from, count, scale });
</script>

<PdfPages {load} key={JSON.stringify([request, version])} note={refs ? tx().previewRefs : ""} />
