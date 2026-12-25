<script lang="ts">
  // Poznámky osoby ve velkém okně: dlouhý text se v něm pohodlně čte i píše.
  // Okno je uvnitř formuláře osoby, takže karta text uloží po opuštění políčka jako jindy.
  import { onMount } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { t } from "$lib/i18n";
  import { openLinkAt } from "./noteLinks";

  let {
    text = $bindable(),
    name,
    readonly = false,
    caret = 0,
    oninput,
    onclose,
  }: {
    text: string;
    /** Jméno osoby do titulku okna. */
    name: string;
    readonly?: boolean;
    /** Kde bude kurzor; po otevření tlačítkem na začátku textu. */
    caret?: number;
    oninput: () => void;
    onclose: () => void;
  } = $props();

  let field: HTMLTextAreaElement;

  onMount(() => {
    field.setSelectionRange(caret, caret);
    field.focus();
    if (!caret) field.scrollTop = 0;
  });

  /** Klávesa Esc políčko neopustí, a karta ukládá až po jeho opuštění. */
  function close() {
    field.blur();
    onclose();
  }
</script>

<Modal title={name ? `${t().editor.notes}: ${name}` : t().editor.notes} wide onclose={close}>
  <textarea bind:this={field} bind:value={text} {readonly} {oninput} onclick={openLinkAt} aria-label={t().editor.notes} data-notes-window></textarea>
  {#snippet footer()}
    <button onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  /* písmo je stejné jako v políčku na kartě */
  textarea { display: block; width: 100%; height: 68vh; box-sizing: border-box; resize: none; padding: 0.8rem 1rem; }
</style>
