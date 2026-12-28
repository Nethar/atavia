<script module lang="ts">
  /** Zavírání předchozího rodokmenu; nový se otevře až po něm, jinak by zavřelo i ten nový. */
  let closing: Promise<unknown> = Promise.resolve();
</script>

<script lang="ts">
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Průvodce spojením s jiným rodokmenem: výběr souboru, shodné osoby (automaticky
  // rozpoznané i ručně označené), volba správných údajů tam, kde se liší, a spojení
  // jako jeden krok, který jde vrátit tlačítkem Zpět.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import ImportWarnings from "$lib/ImportWarnings.svelte";
  import { shrinkLoaded, type ImageSaving } from "../media/shrink.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import { lifespan } from "$lib/labels";
  import type { Edited, ImageFrame } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { api as mediaApi, imageUrl, sizeLabel } from "../media/api";
  import { mediaReplaced } from "$lib/mediaVersion.svelte";
  import ImageChanges from "./ImageChanges.svelte";
  import { ix } from "./imageTexts";
  import type { ImagePlan, ImageReport } from "./images";
  import RecordThumb from "../sources/RecordThumb.svelte";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  interface MergePerson {
    id: number;
    name: string;
    sex: string;
    lifespan: string;
    ident: string;
    parents: string;
    matched: number | null;
    reason: string;
    /** Co u navržené shodné osoby nesouhlasí (třeba jiní rodiče); jinak prázdné. */
    doubt: string;
    by_id: boolean;
  }
  interface Proposal {
    persons: MergePerson[];
    families: number;
    media: number;
  }
  interface Conflict {
    key: string;
    subject: string;
    person: number | null;
    label: string;
    this_value: string;
    other_value: string;
    this_media: number | null;
    other_media: number | null;
    /** U poznámek: poznámky tohoto rodokmenu, které jde nahradit; jinak prázdné. */
    notes: string[];
    /** U rámečku na snímku: dosavadní a nový, oba na obrázku tohoto rodokmenu. */
    frames: [ImageFrame, ImageFrame] | null;
    /** Druhá hodnota dosavadní jen zpřesňuje („1754“ a „3.11.1754“), je proto předem vybraná. */
    finer: boolean;
    /** Zrušení „k ověření“: klíče rozdílů v datu a místě téže události, jinak `null`. */
    verifies: string[] | null;
  }
  /** `true` = hodnota z druhého rodokmenu; u poznámek nechat původní, obě, nebo nahradit n-tou. */
  type Choice = boolean | "keep" | "both" | { replace: number };
  interface Report {
    added_persons: number;
    merged_persons: number;
    added_families: number;
    merged_families: number;
    added_media: number;
    same_media: number;
    changed: boolean;
    images: ImageReport;
  }

  /** `file` je vidět jen při načítání, zadání hesla a chybě; soubor se vybírá hned po otevření. */
  let step = $state<"file" | "persons" | "conflicts">("file");
  let picking = $state(true);
  /** Soubor GEDCOM odkazuje na obrázky na disku. */
  let links = $state(false);
  let path = $state("");
  const fileName = $derived(path.split(/[\\/]/).pop() ?? "");
  let password = $state("");
  let needsPassword = $state(false);
  let sameIdent = $state(false);
  /** Všechny fotky z GEDCOM jen jako odkazy; volba se pamatuje, kdo je má na disku, chce to tak pokaždé. */
  let mediaAsLinks = $state(localStorage.getItem("merge-media-links") === "1");
  let warnings = $state<string[]>([]);
  let busy = $state(false);
  let error = $state("");
  let name = $state("");
  let proposal = $state<Proposal | null>(null);
  /** osoba druhého rodokmenu → osoba tohoto (null = samostatná) */
  let pairs = $state<Record<number, number | null>>({});
  let reasons = $state<Record<number, string>>({});
  let filter = $state<"all" | "matched" | "check" | "single">("all");
  let query = $state("");
  let choosing = $state<MergePerson | null>(null);
  let chosen = $state<number | null>(null);
  let conflicts = $state<Conflict[]>([]);
  /** Snímky, které má soubor odebrat od zápisů nebo vyměnit. */
  let images = $state<ImagePlan>({ changes: [], skipped: [] });
  let choices = $state<Record<string, Choice>>({});
  let previews = $state<Record<number, string>>({});

  const msg = (e: unknown) => errorText(e);
  const thisPerson = (id: number | null) => (id === null ? undefined : app.people.find((p) => p.id === id));
  const thisName = (id: number | null) => {
    const p = thisPerson(id);
    return p ? [p.given, shownSurname(p)].filter(Boolean).join(" ") || t().common.noName : "";
  };

  async function pickFile() {
    const preset = (globalThis as { __mergePick?: string }).__mergePick;
    picking = true;
    const result =
      preset ??
      (await open({
        multiple: false,
        filters: [{ name: tx().fileFilter, extensions: ["atavia", "ancestry", "rodz", "rodx", "rod", "ged", "gdz", "gedcom"] }],
      }).catch(() => null));
    picking = false;
    if (typeof result === "string") {
      path = result;
      needsPassword = false;
      password = "";
      sameIdent = false;
      choices = {};
      whole = null;
      step = "file";
      await start();
    } else if (!proposal) finish();
  }
  onMount(pickFile);

  async function start() {
    busy = true;
    error = "";
    try {
      await closing;
      const r = await invoke<{ name: string; proposal: Proposal; same_ident: boolean; links: boolean; warnings: string[] }>("merge_open", {
        path,
        password: password || null,
        options: { same_ident: sameIdent },
      });
      name = r.name;
      sameIdent = r.same_ident;
      links = r.links;
      warnings = r.warnings;
      setProposal(r.proposal);
      step = "persons";
      // soubor jen s pokyny ke snímkům: není koho spojovat
      if (!r.proposal.persons.length) {
        const plan = await invoke<ImagePlan>("merge_images");
        if (plan.changes.length || plan.skipped.length) await toConflicts();
      }
    } catch (e) {
      const code = (e as { code?: string })?.code;
      if (code === "password_required" || code === "wrong_password") {
        needsPassword = true;
        if (code === "wrong_password") error = tx().wrongPassword;
      } else error = msg(e);
    } finally {
      busy = false;
    }
  }

  function setProposal(p: Proposal) {
    proposal = p;
    pairs = Object.fromEntries(p.persons.map((x) => [x.id, x.matched]));
    reasons = Object.fromEntries(p.persons.map((x) => [x.id, x.reason]));
  }

  async function rematch() {
    busy = true;
    try {
      setProposal(await invoke<Proposal>("merge_proposal", { options: { same_ident: sameIdent } }));
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  /** Navržená shoda, která stojí za kontrolu: nepoznala se podle ID, nebo u ní něco nesouhlasí. */
  const risky = (p: MergePerson) => p.matched !== null && (!p.by_id || !!p.doubt);
  // tyto dvojice nahoře, v dlouhém seznamu by zapadly
  const persons = $derived([...(proposal?.persons ?? [])].sort((a, b) => Number(risky(b)) - Number(risky(a))));
  const toCheck = (p: MergePerson) => risky(p) && pairs[p.id] === p.matched;
  const checkCount = $derived(persons.filter(toCheck).length);
  /** Bez ID by se tu opakovaly všechny spojované osoby. */
  const showCheck = $derived(filter === "check" || (checkCount > 0 && persons.some((p) => p.by_id)));
  /** Hledá se i podle jména shodné osoby; příjmení po sňatku a rodné mívá každý rodokmen jiné. */
  const matchText = (id: number | null) => {
    const p = thisPerson(id);
    return p ? `${p.given} ${p.surname} ${p.given} ${p.birth_surname}` : "";
  };
  const matchedCount = $derived(persons.filter((p) => pairs[p.id] != null).length);
  const visible = $derived(
    persons.filter(
      (p) =>
        (filter === "all" || (filter === "check" ? toCheck(p) : (filter === "matched") === (pairs[p.id] != null))) &&
        (!query.trim() || fold(`${p.name} ${p.lifespan} ${p.ident} ${matchText(pairs[p.id] ?? null)}`).includes(fold(query.trim()))),
    ),
  );
  const pairList = $derived(
    Object.entries(pairs)
      .filter(([, t]) => t != null)
      .map(([o, t]) => [Number(o), t as number] as [number, number]),
  );

  function setPair(other: number, target: number | null) {
    const next = { ...pairs };
    if (target !== null) {
      // jedna osoba tohoto rodokmenu může být spojená jen s jednou osobou druhého
      for (const [o, t] of Object.entries(next)) if (t === target) next[Number(o)] = null;
    }
    next[other] = target;
    pairs = next;
    reasons = { ...reasons, [other]: target === null ? "" : tx().manual };
  }

  async function toConflicts() {
    busy = true;
    error = "";
    try {
      conflicts = await invoke<Conflict[]>("merge_conflicts", { pairs: pairList });
      images = await invoke<ImagePlan>("merge_images");
      const before = choices;
      choices = Object.fromEntries([
        ...conflicts.map((c) => [c.key, choices[c.key] ?? (c.notes.length ? "both" : c.finer)]),
        ...images.changes.map((c) => [c.key, choices[c.key] ?? false]),
      ]);
      for (const c of conflicts) if (c.verifies && !(c.key in before)) choices[c.key] = confirmed(c);
      // po návratu k osobám mohly přibýt další rozdíly, volba pro celý rodokmen platí i pro ně
      if (whole !== null) {
        own = { ...choices, ...own };
        all(whole);
      }
      for (const c of images.changes) if (c.new_media !== null) loadPreview(c.new_media);
      for (const c of conflicts) if (c.other_media !== null) loadPreview(c.other_media);
      step = "conflicts";
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }

  async function loadPreview(id: number) {
    if (previews[id]) return;
    try {
      const bytes = await invoke<ArrayBuffer>("merge_media", { id });
      previews = { ...previews, [id]: URL.createObjectURL(new Blob([bytes])) };
    } catch {
      // náhled chybí, volba jde udělat i bez něj
    }
  }

  const groups = $derived(
    conflicts.reduce<{ subject: string; person: number | null; items: Conflict[] }[]>((acc, c) => {
      const last = acc[acc.length - 1];
      if (last && last.subject === c.subject && last.person === c.person) last.items.push(c);
      else acc.push({ subject: c.subject, person: c.person, items: [c] });
      return acc;
    }, []),
  );

  /** Osoba druhého rodokmenu, která se spojuje s osobou `id` tohoto. */
  const otherOf = (id: number | null) => (id === null ? undefined : persons.find((p) => pairs[p.id] === id));
  /** Omylem spojená osoba se odpojí přímo u rozdílů; ostatní volby zůstanou. */
  async function separate(other: MergePerson) {
    setPair(other.id, null);
    await toConflicts();
  }

  const allChoice = (c: Conflict, other: boolean): Choice => (c.notes.length ? allNotes(c, other) : other);
  /** Volba pro celý rodokmen: vše původní, vše importované, nebo (`null`) každý údaj zvlášť. */
  let whole = $state<boolean | null>(null);
  /** Výběr u osob před volbou pro celý rodokmen, aby se k němu dalo vrátit. */
  let own: Record<string, Choice> = {};
  function all(other: boolean | null) {
    if (whole === null) own = { ...choices };
    whole = other;
    choices = {
      ...choices,
      ...Object.fromEntries(conflicts.map((c) => [c.key, other === null ? (own[c.key] ?? choices[c.key]) : allChoice(c, other)])),
    };
  }

  /** U víc poznámek není jasné, kterou má nová nahradit, proto zůstanou všechny. */
  function allNotes(c: Conflict, other: boolean): Choice {
    if (!other) return "keep";
    return c.notes.length === 1 ? { replace: 0 } : "both";
  }

  /** Políčko, kde uživatel vybíral naposled: u něj se nabídne stejná volba pro podobné. */
  let touched = $state<string | null>(null);
  function choose(c: Conflict, choice: Choice) {
    choices[c.key] = choice;
    whole = null;
    touched = c.key;
    follow([c.key]);
  }
  /** Soubor potvrzuje svoje hodnoty: zůstane-li původní datum nebo místo, zůstane i „k ověření“. */
  const confirmed = (c: Conflict) => (c.verifies ?? []).every((key) => choices[key] === true);
  function follow(changed: string[]) {
    for (const c of conflicts) if (c.verifies?.some((key) => changed.includes(key))) choices[c.key] = confirmed(c);
  }
  /** Podobné jsou všechny texty s volbou „nechat obě / původní / použít importovanou“, jinak tentýž údaj u jiných osob. */
  const similar = (c: Conflict) => conflicts.filter((o) => (c.notes.length ? o.notes.length > 0 : !o.notes.length && o.label === c.label));
  /** Nahradit jde hromadně jen tam, kde je poznámka jedna; jinak není jasné, kterou. */
  const unclear = (o: Conflict, choice: Choice) => typeof choice === "object" && o.notes.length > 1;
  const forSimilar = (choice: Choice): Choice => (typeof choice === "object" ? { replace: 0 } : choice);
  function applyToSimilar(c: Conflict) {
    const choice = choices[c.key];
    whole = null;
    const others = similar(c).filter((o) => o.key !== c.key && !unclear(o, choice));
    choices = { ...choices, ...Object.fromEntries(others.map((o) => [o.key, forSimilar(choice)])) };
    follow(others.map((o) => o.key));
  }

  function noteOptions(c: Conflict): { label: string; value: Choice }[] {
    return [
      { label: tx().noteBoth, value: "both" },
      { label: tx().noteKeep, value: "keep" },
      ...c.notes.map((_, i) => ({
        label: c.notes.length === 1 ? tx().noteReplace : tx().noteReplaceNth(i + 1),
        value: { replace: i },
      })),
    ];
  }
  const sameChoice = (a: Choice, b: Choice) => JSON.stringify(a) === JSON.stringify(b);

  async function merge() {
    busy = true;
    error = "";
    try {
      // velké obrázky, které se vloží, uložit jako JPG? Když se úspora nezjistí, zůstanou, jak jsou.
      const shrink = await shrinkLoaded(() => invoke<ImageSaving[]>("merge_savings", { mediaAsLinks }).catch(() => []));
      const edited = await invoke<Edited<Report>>("merge_apply", { pairs: pairList, choices, mediaAsLinks, shrink });
      app.applyEdited(edited as Edited<unknown>);
      const r = edited.value;
      const kept = conflicts.filter((c) => (c.notes.length ? choices[c.key] === "keep" : !choices[c.key])).length;
      const imagesDone = await finishImages(r.images);
      const done = imagesDone && !persons.length
        ? ix().undo
        : r.changed
          ? tx().done(r.merged_persons, r.added_persons, r.added_families + r.merged_families, r.added_media, r.same_media)
          : kept || images.changes.length
            ? tx().unchanged
            : tx().nothingNew;
      // co zůstalo při starém, je potřeba říct: jinak by rozdíl nikdo nezjistil
      app.notify([imagesDone, done, kept && tx().kept(kept)].filter(Boolean).join(" "));
      finish();
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }

  /** Po odebrání a výměně snímků vrátí disku uvolněné místo a napíše, co se stalo. */
  async function finishImages(r: ImageReport): Promise<string> {
    if (r.replaced) mediaReplaced();
    if (!r.removed && !r.replaced) return "";
    const parts = [ix().done(r)];
    if (r.deleted || r.replaced) {
      try {
        const compacted = await mediaApi.shrink([]);
        app.applyEdited(compacted as Edited<unknown>);
        const { before, after, compact_error } = compacted.value;
        if (compact_error) parts.push(ix().notFreed);
        else if (before > after) parts.push(ix().freed(sizeLabel(before - after), sizeLabel(after)));
      } catch {
        parts.push(ix().notFreed);
      }
    }
    if (r.left) parts.push(ix().left(r.left));
    return parts.join(" ");
  }

  /** Zavření uživatelem; rozběhnuté spojení už zrušit nejde, a proto se na něj počká. */
  function close() {
    if (!(busy && step === "conflicts")) finish();
  }

  function finish() {
    closing = invoke("merge_close").catch(() => {});
    for (const url of Object.values(previews)) URL.revokeObjectURL(url);
    onclose();
  }
</script>

{#if !choosing && !(picking && step === "file")}
<Modal title={name ? tx().titleWith(fileName) : tx().title} onclose={close} wide page={step}>
  {#if step === "file"}
    {#if busy}<p class="muted">{tx().loading}</p>{/if}
    {#if needsPassword}
      <form class="password" onsubmit={(e) => { e.preventDefault(); start(); }}>
        <!-- svelte-ignore a11y_autofocus -->
        <label>{tx().passwordProtected} <input type="password" bind:value={password} autofocus /></label>
        <button type="submit" disabled={busy}>{tx().open}</button>
      </form>
    {/if}
  {:else if step === "persons"}
    <p class="muted small">
      {tx().summary(name, persons.length, proposal?.families ?? 0, proposal?.media ?? 0)}
      <b>{matchedCount}</b>{tx().willMerge(matchedCount)}<b>{persons.length - matchedCount}</b>{tx().willAdd(persons.length - matchedCount)}
    </p>
    {#if warnings.length}
      <details class="small warnings">
        <summary>{tx().warnings(warnings.length)}</summary>
        <ImportWarnings {warnings} />
      </details>
    {/if}
    <div class="bar">
      <div class="tabs" role="tablist">
        {#each [["all", tx().tabAll(persons.length)], ["matched", tx().tabMatched(matchedCount)], ...(showCheck ? [["check", tx().tabCheck(checkCount), tx().tabCheckTitle]] : []), ["single", tx().tabSingle(persons.length - matchedCount)]] as [key, label, title]}
          <button role="tab" {title} class:on={filter === key} aria-selected={filter === key} onclick={() => (filter = key as typeof filter)}>{label}</button>
        {/each}
      </div>
      <input type="search" bind:value={query} placeholder={tx().search} />
      <label class="check small" title={tx().rematchTitle}>
        <input type="checkbox" bind:checked={sameIdent} onchange={rematch} /> {tx().rematch}
      </label>
    </div>
    <table>
      <thead><tr><th>{tx().otherColumn(name)}</th><th>{tx().thisColumn}</th><th></th></tr></thead>
      <tbody>
        {#each visible as p (p.id)}
          {@const match = pairs[p.id] ?? null}
          <tr class:matched={match !== null}>
            <td>
              <div><span class="sex {p.sex}"></span>{p.name || t().common.noName}</div>
              <div class="muted small">{[p.lifespan, p.parents && tx().parents(p.parents), tx().id(p.ident)].filter(Boolean).join(" · ")}</div>
            </td>
            <td>
              {#if match !== null}
                <div>{thisName(match)} <span class="muted small">{thisPerson(match) ? lifespan(thisPerson(match)!) : ""}</span></div>
                <div class="muted small">{reasons[p.id]}</div>
                {#if p.doubt && match === p.matched}<div class="doubt small">⚠ {p.doubt}</div>{/if}
              {:else}
                <span class="muted">{tx().newPerson}</span>
              {/if}
            </td>
            <td class="actions">
              {#if match !== null}
                <button onclick={() => setPair(p.id, null)} title={tx().notSameTitle}>{tx().notSame}</button>
              {/if}
              <button onclick={() => { choosing = p; chosen = match; }}>{match !== null ? tx().change : tx().sameAs}</button>
            </td>
          </tr>
        {:else}
          <tr><td colspan="3" class="muted">{tx().nobody}</td></tr>
        {/each}
      </tbody>
    </table>
    {#if links}
      <div class="links small" role="radiogroup" aria-label={tx().mediaLabel}>
        <span class="muted">{tx().mediaLabel}</span>
        {#each [[false, tx().mediaEmbed], [true, tx().mediaAsLinks]] as [value, label]}
          <label class="check">
            <input
              type="radio"
              name="merge-media"
              checked={mediaAsLinks === value}
              onchange={() => {
                mediaAsLinks = value as boolean;
                localStorage.setItem("merge-media-links", value ? "1" : "0");
              }}
            />
            {label}
          </label>
        {/each}
      </div>
    {/if}
  {:else}
    {#if images.changes.length || images.skipped.length}
      <ImageChanges plan={images} bind:choices {previews} />
    {/if}
    {#if !conflicts.length}
      {#if persons.length || !(images.changes.length || images.skipped.length)}<p>{tx().noConflicts}</p>{/if}
    {:else}
      <div class="top">
      <p class="muted small">
        {tx().conflictsIntro}
        {#if conflicts.some((c) => c.finer)}{tx().finerIntro}{/if}
      </p>
      <div class="whole" role="radiogroup" aria-label={tx().allLabel}>
        <span class="label">{tx().allLabel}</span>
        {#each [[false, tx().allThis, tx().allThisHint], [true, tx().allOther, tx().allOtherHint], [null, tx().allMixed, tx().allMixedHint]] as const as [other, label, hint]}
          <label class="option" class:on={whole === other}>
            <input type="radio" name="merge-all" checked={whole === other} onchange={() => all(other)} />
            <span><b>{label}</b><br /><span class="muted">{hint}</span></span>
          </label>
        {/each}
      </div>
      </div>
      {#snippet similarChoice(c: Conflict)}
        {@const all = similar(c)}
        {#if touched === c.key && all.length > 1}
          {@const choice = choices[c.key]}
          {@const left = all.filter((o) => o.key !== c.key && unclear(o, choice)).length}
          {#if all.some((o) => o.key !== c.key && !unclear(o, choice) && !sameChoice(choices[o.key], forSimilar(choice)))}
            <button class="link" onclick={() => applyToSimilar(c)}>{tx().useForSimilar(all.length - left)}</button>
          {:else if all.length - left > 1}
            <span class="muted small similar" role="status">✓ {tx().usedForSimilar(all.length - left)}{#if left}&ensp;{tx().severalNotes(left)}{/if}</span>
          {/if}
        {/if}
      {/snippet}
      <div class="conflicts">
        {#each groups as g}
          {@const other = otherOf(g.person)}
          <h3>
            {g.subject || t().common.noName}
            {#if other}
              {#if other.name !== g.subject}
                <span class="muted small">{[tx().inFile(name, other.name || t().common.noName), other.lifespan].filter(Boolean).join(" · ")}</span>
              {/if}
              <button class="link" onclick={() => separate(other)} disabled={busy} title={tx().separateTitle}>{tx().notSame}</button>
            {/if}
          </h3>
          {#each g.items as c (c.key)}
            {#if c.notes.length}
            <div class="conflict note" role="radiogroup" aria-label={c.label}>
              <span class="label">{c.label}</span>
              <div class="texts">
                {#each c.notes as text, i}
                  <div class="text">
                    <span class="muted small">{c.notes.length === 1 ? tx().noteThis : tx().noteNth(i + 1)}</span>
                    <div class="value">{text}</div>
                  </div>
                {/each}
              </div>
              <div class="texts">
                <div class="text">
                  <span class="muted small">{tx().noteImported}</span>
                  <div class="value">{c.other_value}</div>
                </div>
              </div>
              <div class="answers">
                {#each noteOptions(c) as o}
                  <label class="option" class:on={sameChoice(choices[c.key], o.value)}>
                    <input type="radio" name={c.key} checked={sameChoice(choices[c.key], o.value)} onchange={() => choose(c, o.value)} />
                    {o.label}
                  </label>
                {/each}
                {@render similarChoice(c)}
              </div>
            </div>
            {:else if c.verifies}
            <label class="option verify" class:on={choices[c.key] === true}>
              <input type="checkbox" checked={choices[c.key] === true} onchange={(e) => { choices[c.key] = e.currentTarget.checked; whole = null; }} />
              <span class="value">{c.label}{#if c.this_value}<br /><span class="muted small">{c.this_value}</span>{/if}</span>
            </label>
            {:else}
            <div class="conflict">
              <span class="label">{c.label}</span>
              <label class="option" class:on={!choices[c.key]}>
                <input type="radio" name={c.key} checked={!choices[c.key]} onchange={() => choose(c, false)} />
                {#if c.frames}
                  <RecordThumb media={c.frames[0].media} frames={[c.frames[0]]} width={12.5} height={4.5} alt={c.label} />
                {:else if c.this_media !== null}
                  <img src={imageUrl(c.this_media)} alt={tx().portraitThis} use:hoverPreview={imageUrl(c.this_media)} />
                {:else}<span class="value">{c.this_value}</span>{/if}
                <span class="muted small">{tx().thisTree}</span>
              </label>
              <label class="option" class:on={choices[c.key] === true}>
                <input type="radio" name={c.key} checked={choices[c.key] === true} onchange={() => choose(c, true)} />
                {#if c.frames}
                  <RecordThumb media={c.frames[1].media} frames={[c.frames[1]]} width={12.5} height={4.5} alt={c.label} />
                {:else if c.other_media !== null}
                  {#if previews[c.other_media]}<img src={previews[c.other_media]} alt={tx().portraitOther} use:hoverPreview={previews[c.other_media]} />{:else}<span class="muted">{tx().image}</span>{/if}
                {:else}<span class="value">{c.other_value}</span>{/if}
                <span class="muted small">{tx().imported}</span>
              </label>
              {#if touched === c.key && similar(c).length > 1}<div class="answers">{@render similarChoice(c)}</div>{/if}
            </div>
            {/if}
          {/each}
        {/each}
      </div>
    {/if}
  {/if}

  {#if error}<p class="error">{error}</p>{/if}

  {#snippet footer()}
    {#if step === "persons"}
      <button onclick={pickFile} disabled={busy}>{tx().otherTree}</button>
    {:else if step === "conflicts"}
      <button onclick={() => (step = "persons")}>{tx().backToPersons}</button>
    {/if}
    <span style="flex: 1"></span>
    <button onclick={finish}>{t().common.cancel}</button>
    {#if step === "file"}
      <button class="primary" onclick={pickFile} disabled={busy}>{tx().pick}</button>
    {:else if step === "persons"}
      <button class="primary" onclick={toConflicts} disabled={busy}>{tx().next}</button>
    {:else}
      <button class="primary" onclick={merge} disabled={busy}>{busy ? tx().merging : tx().merge}</button>
    {/if}
  {/snippet}
</Modal>
{/if}

{#if choosing}
  {@const other = choosing}
  <Modal title={tx().sameFor(other.name || t().common.noName)} onclose={() => (choosing = null)}>
    <p class="muted small">{[other.lifespan, other.parents && tx().parents(other.parents)].filter(Boolean).join(" · ")}</p>
    <PersonPicker
      people={app.people}
      bind:selected={chosen}
      onpick={(id) => {
        setPair(other.id, id);
        choosing = null;
      }}
    />
    {#snippet footer()}
      <button onclick={() => (choosing = null)}>{t().common.cancel}</button>
      <button
        class="primary"
        disabled={chosen === null}
        onclick={() => {
          setPair(other.id, chosen);
          choosing = null;
        }}>{tx().markSame}</button
      >
    {/snippet}
  </Modal>
{/if}

<style>
  p { margin: 0 0 0.75rem; }
  .check { display: flex; gap: 0.4rem; align-items: center; }
  .links { display: flex; flex-wrap: wrap; gap: 0.35rem 1rem; margin-top: 0.75rem; }
  .warnings { margin-bottom: 0.6rem; }
  .password { display: flex; gap: 0.5rem; align-items: center; margin-top: 0.75rem; }
  .bar { display: flex; gap: 0.6rem; align-items: center; margin-bottom: 0.5rem; flex-wrap: wrap; }
  .bar input[type="search"] { flex: 1; min-width: 8rem; }
  .tabs { display: flex; gap: 0.3rem; }
  .tabs button { font-size: 0.8rem; padding: 0.2rem 0.55rem; border-radius: 1rem; }
  .tabs button.on { border-color: var(--accent); color: var(--accent); }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-weight: 500; font-size: 0.8rem; color: var(--muted); padding: 0.2rem 0.4rem; }
  td { padding: 0.35rem 0.4rem; border-top: 1px solid var(--border); vertical-align: top; }
  tr.matched td:nth-child(2) { color: var(--accent); }
  .actions { white-space: nowrap; text-align: right; }
  .actions button { font-size: 0.8rem; padding: 0.15rem 0.5rem; }
  .sex { display: inline-block; width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); margin-right: 0.4rem; }
  .sex.M { background: var(--male); }
  .sex.F { background: var(--female); }
  /* zůstává nahoře, posouvá se jen seznam pod ní; v nízkém okně by seznamu nezbylo místo */
  .top { margin: -1rem -1rem 0; padding: 1rem 1rem 0.8rem; background: var(--panel); border-bottom: 1px solid var(--border); }
  @media (min-height: 34rem) {
    .top { position: sticky; top: -1rem; z-index: 1; }
    .conflicts label { scroll-margin-top: 11rem; }
  }
  :global(.images) + .top { margin-top: 0; }
  .whole { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.35rem 0.6rem; }
  .whole .label { grid-column: 1 / -1; font-weight: 600; }
  .whole .option { gap: 0.6rem; padding: 0.75rem 0.8rem; border-width: 2px; border-radius: 0.5rem; }
  .whole .option:hover { border-color: var(--accent); }
  .whole b { font-size: 1.05rem; }
  .whole .muted { font-size: 0.85rem; }
  .conflicts h3 { font-size: 0.9rem; margin: 0.9rem 0 0.3rem; }
  .conflicts h3 .muted { font-weight: 400; margin-left: 0.4rem; }
  .conflict { display: grid; grid-template-columns: 10rem 1fr 1fr; gap: 0.5rem; align-items: stretch; margin-bottom: 0.35rem; }
  .conflict .label { color: var(--muted); font-size: 0.85rem; padding-top: 0.35rem; }
  .option {
    display: flex; gap: 0.4rem; align-items: center; padding: 0.3rem 0.5rem; border: 1px solid var(--border);
    border-radius: 0.35rem; cursor: pointer;
  }
  .option.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .option img { width: 4.5rem; height: 5.5rem; object-fit: cover; border-radius: 0.25rem; }
  .option .small { margin-left: auto; }
  .verify { margin-bottom: 0.35rem; }
  .value { white-space: pre-line; overflow-wrap: anywhere; min-width: 0; max-height: 16rem; overflow-y: auto; }
  .conflict.note { margin-bottom: 0.8rem; }
  .texts { display: flex; flex-direction: column; gap: 0.35rem; min-width: 0; }
  .text { flex: 1; padding: 0.3rem 0.5rem; border: 1px solid var(--border); border-radius: 0.35rem; }
  .answers { grid-column: 2 / -1; display: flex; flex-wrap: wrap; gap: 0.35rem; }
  .similar { align-self: center; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.3rem; font-size: 0.85rem; }
  .muted { color: var(--muted); }
  .doubt { color: var(--danger); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); margin-top: 0.75rem; }
</style>
