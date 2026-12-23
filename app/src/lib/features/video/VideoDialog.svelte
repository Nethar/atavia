<script lang="ts" module>
  /** Vybrané fotky osob („soubor|osoba“); platí do konce programu, i po zavření okna. */
  const remembered = $state<Record<string, number[]>>({});
</script>

<script lang="ts">
  // Pro sociální sítě: krátké animované video nebo obrázek vybrané osoby.
  // Vlevo se video rovnou přehrává (u obrázku je tam hotový snímek), vpravo se
  // volí video/obrázek, koncept, formát a soukromí; „Uložit video…“ vykreslí
  // stejné snímky v plném rozlišení do MP4, „Uložit obrázek…“ jeden snímek do PNG.
  import CloseSave from "$lib/CloseSave.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/Modal.svelte";
  import { today } from "../anniversaries/calendar";
  import PlacesDialog from "../places/PlacesDialog.svelte";
  import type { FeatureProps } from "../types";
  import { encoder, noAudioEncoder, render } from "./encode";
  import { renderMusic } from "./music";
  import PhotoPicker from "./PhotoPicker.svelte";
  import { shownPhotos } from "./photos";
  import { defaultTitle, emptyReason, prepare, type Scene } from "./scenes";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";
  import {
    CONCEPTS,
    FORMATS,
    LIVING_MODES,
    MUSIC,
    OUTPUTS,
    SIZES,
    loadOptions,
    safeFileName,
    storeOptions,
    type VideoData,
  } from "./types";

  let { app, onclose }: FeatureProps = $props();

  let options = $state(loadOptions());
  let data = $state<VideoData | null>(null);
  let title = $state("");
  let titleEdited = $state(false);
  // Správa míst otevřená z poznámky u cesty rodiny; po zavření se data načtou znovu
  let placesOpen = $state(false);
  let reload = $state(0);
  let scene = $state<Scene | null>(null);
  let error = $state("");
  let progress = $state<number | null>(null);
  let copied = $state(false);
  const image = $derived(options.output === "image");
  let cancel = false;
  // Životní příběh: vybrané fotky osoby (null = automaticky) a okno s výběrem.
  // V obrázku se fotky z časové osy nevybírají.
  let picking = $state(false);
  const photoKey = $derived(`${app.tree?.path ?? ""}|${app.selected}`);
  const picked = $derived(remembered[photoKey] ?? null);
  const scenePhotos = $derived(options.concept === "life" && !image ? picked : null);
  /** Všechno, co mění výsledek; po uložení je hlavní tlačítko „Zavřít“, dokud se něco z toho nezmění. */
  const current = $derived(JSON.stringify([app.selected, app.version, reload, title, options, scenePhotos]));
  let savedAs = $state("");
  let canvas = $state<HTMLCanvasElement | null>(null);
  let started = performance.now();

  /** Rodokmen roste k potomkům (jen u konceptu Rodokmen roste). */
  const toDescendants = $derived(options.concept === "tree" && options.descendants);
  const reason = $derived(data ? emptyReason(data, options.concept, toDescendants) : null);
  const online = (() => {
    try {
      return localStorage.getItem("mapOnline") !== "0";
    } catch {
      return true;
    }
  })();

  // data osoby
  $effect(() => {
    const person = app.selected;
    const { generations, living } = options;
    const descendants = toDescendants;
    void app.version;
    void reload;
    if (person === null) {
      data = null;
      return;
    }
    invoke<VideoData | null>("video_data", { person, options: { generations, living, descendants }, today: today() })
      .then((d) => (data = d))
      .catch((e) => (error = errorText(e)));
  });

  $effect(() => storeOptions({ ...options }));

  // výchozí nadpis podle konceptu, dokud ho uživatel nepřepíše
  $effect(() => {
    if (data && !titleEdited) title = defaultTitle(data, options.concept, toDescendants);
  });

  // scéna
  $effect(() => {
    const d = data;
    const input = { concept: options.concept, format: options.format, title, signature: options.signature, online, descendants: toDescendants, photos: scenePhotos };
    scene = null;
    if (!d || emptyReason(d, input.concept, input.descendants)) return;
    let stale = false;
    document.fonts
      .load(`700 40px "Source Serif 4 Variable"`)
      .catch(() => {})
      .then(() => prepare({ data: d, ...input }))
      .then((s) => {
        if (!stale) {
          scene = s;
          started = performance.now();
        }
      })
      .catch((e) => (error = errorText(e)));
    return () => (stale = true);
  });

  // hudba v náhledu: hraje ve smyčce stejně dlouhé jako náhled (video + 1 s pauza)
  $effect(() => {
    const s = scene;
    const kind = options.music;
    if (!s || image || kind === "none") return;
    let stale = false;
    let ctx: AudioContext | null = null;
    renderMusic(kind, s.duration + 1)
      .then((buf) => {
        if (stale) return;
        ctx = new AudioContext();
        const src = ctx.createBufferSource();
        src.buffer = buf;
        src.loop = true;
        src.connect(ctx.destination);
        const at = (((performance.now() - started) / 1000) % buf.duration + buf.duration) % buf.duration;
        src.start(0, at);
        // bez předchozího kliknutí může okno zvuk pozdržet; po prvním kliknutí se rozezní
        if (ctx.state === "suspended") {
          const c = ctx;
          window.addEventListener("pointerdown", () => void c.resume(), { once: true });
        }
      })
      .catch(() => {});
    return () => {
      stale = true;
      void ctx?.close().catch(() => {});
    };
  });

  // přehrávání náhledu (u obrázku jen hotový snímek)
  $effect(() => {
    const s = scene;
    const c = canvas;
    const still = image;
    if (!s || !c) return;
    let frame = 0;
    let size = "";
    const box = c.parentElement!;
    const draw = () => {
      const dpr = Math.min(2, devicePixelRatio || 1);
      const scale = Math.min((box.clientWidth - 16) / s.width, (box.clientHeight - 16) / s.height);
      const cw = Math.max(1, Math.floor(s.width * scale));
      const ch = Math.max(1, Math.floor(s.height * scale));
      if (c.width !== cw * dpr || c.height !== ch * dpr) {
        c.width = cw * dpr;
        c.height = ch * dpr;
        c.style.width = `${cw}px`;
        c.style.height = `${ch}px`;
      }
      const g = c.getContext("2d")!;
      g.setTransform(scale * dpr, 0, 0, scale * dpr, 0, 0);
      if (still) {
        // obrázek se překreslí jen při změně velikosti okna
        const now = `${c.width}x${c.height}`;
        if (now !== size) {
          size = now;
          s.still(g);
        }
      } else s.draw(g, ((performance.now() - started) / 1000) % (s.duration + 1));
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  });

  /** Obrázek v plném rozlišení jako PNG. */
  function stillPng(): Promise<Blob | null> {
    const s = scene!;
    const c = document.createElement("canvas");
    c.width = s.width;
    c.height = s.height;
    s.still(c.getContext("2d")!);
    return new Promise((r) => c.toBlob(r, "image/png"));
  }

  async function saveImage() {
    if (!scene || !data) return;
    error = "";
    // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
    const hook = window as unknown as { __videoSave?: string };
    const path = hook.__videoSave ?? (await save({
      defaultPath: `${safeFileName(tx().fileName(data.person.name, tx().concepts[options.concept]))}.png`,
      filters: [{ name: tx().imageFilter, extensions: ["png"] }],
    }));
    if (!path) return;
    const saving = current;
    try {
      const blob = await stillPng();
      if (!blob) throw new Error("PNG");
      await invoke("video_save", new Uint8Array(await blob.arrayBuffer()), { headers: { path: encodeURIComponent(path) } });
      app.notify(tx().imageSaved(path.split(/[\\/]/).pop() ?? path));
      savedAs = saving;
    } catch (e) {
      error = errorText(e);
    }
  }

  async function copyImage() {
    if (!scene) return;
    error = "";
    try {
      // ClipboardItem s příslibem, aby Safari (WebKit) neztratilo oprávnění během kreslení
      await navigator.clipboard.write([new ClipboardItem({ "image/png": stillPng().then((b) => b ?? Promise.reject(new Error("PNG"))) })]);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      error = tx().copyFailed;
    }
  }

  async function saveVideo() {
    if (!scene || !data) return;
    error = "";
    const [w, h] = SIZES[options.format];
    const how = await encoder(w, h);
    if (!how) {
      error = tx().noEncoder;
      return;
    }
    const path = await save({
      defaultPath: `${safeFileName(tx().fileName(data.person.name, tx().concepts[options.concept]))}.mp4`,
      filters: [{ name: tx().fileFilter, extensions: ["mp4"] }],
    });
    if (!path) return;
    cancel = false;
    progress = 0;
    const saving = current;
    try {
      const done = await render(scene, path, how, (p) => (progress = p), () => cancel, options.music);
      if (done) {
        app.notify(tx().saved(path.split(/[\\/]/).pop() ?? path));
        savedAs = saving;
      }
    } catch (e) {
      error = (e as { message?: string })?.message === noAudioEncoder ? tx().noAudio : (errorText(e));
    } finally {
      progress = null;
    }
  }
</script>

<Modal title={tx().title} {onclose} wide>
  <div class="layout">
    <div class="stage" class:landscape={SIZES[options.format][0] > SIZES[options.format][1]}>
      {#if app.selected === null}
        <p class="empty">{tx().noPerson}</p>
      {:else if reason}
        <p class="empty">{reason}</p>
      {:else}
        <canvas bind:this={canvas} aria-label={tx().concepts[options.concept]}></canvas>
      {/if}
    </div>
    <div class="form">
      <div class="outputs" role="radiogroup" aria-label={tx().output}>
        {#each OUTPUTS as o (o)}
          <label class="seg" class:on={options.output === o}>
            <input type="radio" name="video-output" value={o} bind:group={options.output} />
            {tx().outputs[o]}
          </label>
        {/each}
      </div>
      <fieldset class="concepts">
        <legend>{tx().concept}</legend>
        {#each CONCEPTS as c (c)}
          <label class="choice" class:on={options.concept === c}>
            <input type="radio" name="video-concept" value={c} bind:group={options.concept} />
            <span><b>{tx().concepts[c]}</b><small>{tx().conceptHints[c]}</small></span>
          </label>
        {/each}
      </fieldset>
      <label class="row">
        {tx().format}
        <select bind:value={options.format} title={tx().formatHint}>
          {#each FORMATS as f (f)}<option value={f}>{tx().formats[f]}</option>{/each}
        </select>
      </label>
      <label class="row">
        {tx().heading}
        <input type="text" bind:value={title} oninput={() => (titleEdited = true)} />
      </label>
      {#if options.concept === "tree"}
        <label class="row">
          {tx().direction}
          <select data-option="video-direction" bind:value={() => (options.descendants ? "down" : "up"), (v: string) => (options.descendants = v === "down")}>
            <option value="up">{tx().toAncestors}</option>
            <option value="down">{tx().toDescendants}</option>
          </select>
        </label>
      {/if}
      {#if options.concept === "tree" || options.concept === "journey"}
        <label class="row">
          {toDescendants ? tx().generationsDesc : tx().generations}
          <input class="num" type="number" min="1" max="12" bind:value={options.generations} />
        </label>
      {/if}
      {#if options.concept === "life" && !image && !reason && data?.photos.length}
        <div class="row">
          <span>{tx().photos}</span>
          <span class="photos">
            {tx().photosCount(shownPhotos(data.photos, picked).length, data.photos.length)} ·
            <button class="link" onclick={() => (picking = true)}>{tx().photosPick}</button>
          </span>
        </div>
      {/if}
      {#if options.concept === "journey" && data}
        <div class="coords">
          <p>{tx().coordsNote}</p>
          {#if data.journey_missing > 0}<p><b>{tx().coordsMissing(data.journey_missing)}</b></p>{/if}
          <button class="link" onclick={() => (placesOpen = true)}>{tx().openPlaces}</button>
        </div>
      {/if}
      <label class="row">
        {tx().living}
        <select bind:value={options.living}>
          {#each LIVING_MODES as m (m)}<option value={m}>{tx().livingModes[m]}</option>{/each}
        </select>
      </label>
      <label><input type="checkbox" bind:checked={options.signature} /> {tx().signature}</label>
      {#if !image}
        <label class="row">
          {tx().music}
          <select bind:value={options.music}>
            {#each MUSIC as m (m)}<option value={m}>{tx().musics[m]}</option>{/each}
          </select>
        </label>
      {/if}
      <p class="note">{image ? tx().hintImage : options.music === "none" ? tx().hint : tx().hintMusic}</p>
      {#if progress !== null}
        <progress max="1" value={progress}></progress>
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </div>
  {#snippet footer()}
    {#if progress !== null}
      <span class="saving">{tx().saving(Math.round(progress * 100))}</span>
      <button onclick={() => (cancel = true)}>{tx().cancel}</button>
    {:else if image}
      <CloseSave done={savedAs === current} save={tx().saveImage} onsave={saveImage} {onclose} disabled={!scene}>
        <button onclick={copyImage} disabled={!scene}>{copied ? tx().copied : tx().copyImage}</button>
      </CloseSave>
    {:else}
      <CloseSave done={savedAs === current} save={tx().save} onsave={saveVideo} {onclose} disabled={!scene}>
        <button onclick={() => (started = performance.now())} disabled={!scene}>{tx().play}</button>
      </CloseSave>
    {/if}
  {/snippet}
</Modal>

{#if picking && data}
  <PhotoPicker
    photos={data.photos}
    {picked}
    onpick={(ids) => {
      if (ids) remembered[photoKey] = ids;
      else delete remembered[photoKey];
    }}
    onclose={() => (picking = false)}
  />
{/if}

{#if placesOpen}
  <PlacesDialog
    {app}
    onclose={() => {
      placesOpen = false;
      reload++;
    }}
  />
{/if}

<style>
  .layout { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(16rem, 1fr); gap: 1rem; min-height: 30rem; }
  .stage {
    display: flex; align-items: center; justify-content: center;
    background: #0b1418; border-radius: var(--radius, 0.5rem); height: min(68vh, 36rem);
  }
  .stage canvas { display: block; border-radius: 0.35rem; box-shadow: 0 6px 20px #0008; }
  .empty { color: #c9d6d3; padding: 1.5rem; text-align: center; max-width: 24rem; }
  .form { display: flex; flex-direction: column; gap: 0.7rem; }
  .outputs { display: flex; border: 1px solid var(--border); border-radius: 0.5rem; overflow: hidden; align-self: flex-start; }
  .seg { padding: 0.3rem 0.9rem; cursor: pointer; gap: 0; }
  .seg + .seg { border-left: 1px solid var(--border); }
  .seg.on { background: var(--accent); color: var(--accent-ink, #fff); }
  .seg input { position: absolute; opacity: 0; pointer-events: none; }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.4rem 0.6rem; display: flex; flex-direction: column; gap: 0.3rem; margin: 0; }
  legend { padding: 0 0.3rem; }
  .choice { display: flex; gap: 0.5rem; align-items: flex-start; padding: 0.35rem 0.4rem; border-radius: 0.35rem; cursor: pointer; }
  .choice.on { background: var(--selected, rgba(127, 127, 127, 0.15)); }
  .choice span { display: flex; flex-direction: column; }
  .choice small { color: var(--muted); }
  label { display: flex; align-items: center; gap: 0.45rem; }
  /* popisky v jednom sloupci a ovládací prvky pod sebou, všechny stejně široké */
  .row { display: grid; grid-template-columns: 8.5rem minmax(0, 1fr); gap: 0.45rem; }
  .row input[type="text"], .row select { width: 100%; box-sizing: border-box; }
  .row .num { width: 4.5rem; }
  .note { color: var(--muted); font-size: 0.9rem; margin: 0; }
  .coords {
    font-size: 0.9rem; padding: 0.5rem 0.7rem; border-radius: var(--radius);
    background: var(--panel-2); border: 1px solid var(--border);
  }
  .coords p { margin: 0 0 0.3rem; }
  .link {
    border: none; background: transparent; padding: 0; color: var(--accent);
    text-decoration: underline; cursor: pointer; font-size: inherit;
  }
  .error { color: var(--danger); margin: 0; }
  progress { width: 100%; }
  .saving { margin-right: auto; }
  @media (max-width: 760px) { .layout { grid-template-columns: 1fr; } }
</style>
