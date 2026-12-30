<script lang="ts">
  // Oddíl okna Nastavení: země, kde uživatel pátrá. Změna platí hned.
  import type { SettingsProps } from "../types";
  import CountryChoice from "./CountryChoice.svelte";
  import { tx } from "./texts";

  let {}: SettingsProps = $props();
</script>

<CountryChoice />
<p class="muted small">{tx().hint}</p>
