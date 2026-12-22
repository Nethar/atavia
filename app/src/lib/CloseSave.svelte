<script lang="ts">
  // Dvojice tlačítek „Zavřít“ a „Uložit…“ v okně, které po uložení zůstává otevřené.
  // Dokud není uloženo, je hlavní (barevné) „Uložit…“; po uložení (`done`) „Zavřít“. Mění se
  // jen barva: pořadí, místo ani velikost tlačítek se nemění. Enter patří hlavnímu tlačítku.
  import { untrack, type Snippet } from "svelte";
  import { t } from "$lib/i18n";

  let {
    done,
    save,
    onsave,
    onclose,
    disabled = false,
    children,
  }: {
    /** Uloženo a od té doby se nic nezměnilo. */
    done: boolean;
    /** Text tlačítka pro uložení. */
    save: string;
    onsave: () => void;
    onclose: () => void;
    disabled?: boolean;
    /** Další tlačítka mezi „Zavřít“ a „Uložit…“. */
    children?: Snippet;
  } = $props();

  let closeButton = $state<HTMLButtonElement | null>(null);
  let saveButton = $state<HTMLButtonElement | null>(null);

  $effect(() => {
    const main = done ? closeButton : saveButton;
    untrack(() => {
      // rozepsané pole ani jiné vybrané tlačítko o zaměření nepřijde
      const active = document.activeElement;
      if (!active || active === document.body || active === closeButton || active === saveButton) main?.focus();
    });
  });
</script>

<!-- podržený Enter z „Uložit…“ nesmí okno zavřít dřív, než je vidět výsledek -->
<button class="pair" class:primary={done} bind:this={closeButton} onclick={onclose} onkeydown={(e) => e.key === "Enter" && e.repeat && e.preventDefault()}>{t().common.close}</button>
{@render children?.()}
<!-- druhé kliknutí rychlého dvojkliku neukládá znovu -->
<button class="pair" class:primary={!done} bind:this={saveButton} onclick={(e) => e.detail < 2 && onsave()} {disabled}>{save}</button>

<style>
  /* obě tlačítka mají okraje hlavního tlačítka, aby se změnou barvy nic neposunulo */
  .pair { padding: 0.5rem 1rem; }
  :global(:root[data-density="compact"]) .pair { padding-left: 0.75rem !important; padding-right: 0.75rem !important; }
</style>
