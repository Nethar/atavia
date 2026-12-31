<script lang="ts">
  // Na pozadí: po otevření rodokmenu, každé úpravě, změně domovské osoby
  // načte z jádra přímé předky a děti zemřelé v útlém věku. Načítají se vždy:
  // ve stromech je zapíná vzhled boxů a každý uložený strom ho může mít vlastní.
  import { invoke } from "@tauri-apps/api/core";
  import type { BackgroundProps } from "../types";
  import { setMarks, YOUNG_MAX } from "./marks.svelte";

  let { app }: BackgroundProps = $props();
  let run = 0;

  $effect(() => {
    const tree = app.tree;
    const key = [app.version, tree?.path, tree?.home_person];
    void key;
    if (!tree) {
      setMarks(false, [], []);
      return;
    }
    const home = tree.home_person != null;
    const mine = ++run;
    invoke<{ ancestors: number[]; died_young: { id: number; years: number; age: string }[] }>("lineage_marks", {
      ancestors: true,
      youngAge: YOUNG_MAX,
    })
      .then((m) => {
        if (mine === run) setMarks(home, m.ancestors, m.died_young);
      })
      .catch(() => {
        if (mine === run) setMarks(home, [], []);
      });
  });
</script>
