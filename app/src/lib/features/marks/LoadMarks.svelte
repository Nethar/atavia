<script lang="ts">
  // Na pozadí: po otevření rodokmenu, každé úpravě, změně domovské osoby nebo voleb
  // načte z jádra přímé předky a děti zemřelé v útlém věku.
  import { invoke } from "@tauri-apps/api/core";
  import type { BackgroundProps } from "../types";
  import { markPrefs, setMarks } from "./marks.svelte";

  let { app }: BackgroundProps = $props();
  let run = 0;

  $effect(() => {
    const tree = app.tree;
    const key = [app.version, tree?.path, tree?.home_person, markPrefs.ancestors, markPrefs.young, markPrefs.youngAge];
    void key;
    if (!tree || (!markPrefs.ancestors && !markPrefs.young)) {
      setMarks([], []);
      return;
    }
    const mine = ++run;
    invoke<{ ancestors: number[]; died_young: { id: number; age: string }[] }>("lineage_marks", {
      ancestors: markPrefs.ancestors,
      youngAge: markPrefs.young ? markPrefs.youngAge : null,
    })
      .then((m) => {
        if (mine === run) setMarks(m.ancestors, m.died_young);
      })
      .catch(() => {
        if (mine === run) setMarks([], []);
      });
  });
</script>
