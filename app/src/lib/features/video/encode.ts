// Uložení videa: snímky scény se kódují do H.264 přes WebCodecs (macOS, Windows,
// novější Linux) a balí do MP4 knihovnou Mediabunny. Kde WebCodecs chybí, pošlou
// se snímky jako JPEG do programu a video složí ffmpeg.
import { invoke } from "@tauri-apps/api/core";
// Mediabunny (stovky kB) se načte až při prvním použití okna videa, ne při startu programu.
import type { AudioBufferSource, BufferTarget } from "mediabunny";
import type { Scene } from "./scenes";
import { renderMusic, toWav } from "./music";
import { FPS, type Music } from "./types";

/** Hláška, když okno neumí hudbu zakódovat (doplní okno videa svým textem). */
export const noAudioEncoder = "NO_AUDIO_ENCODER";

export type Encoder = "webcodecs" | "ffmpeg" | null;

/** Jak tady jde video zakódovat. */
export async function encoder(width: number, height: number): Promise<Encoder> {
  try {
    const { canEncodeVideo, QUALITY_HIGH } = await import("mediabunny");
    if (typeof VideoEncoder !== "undefined" && (await canEncodeVideo("avc", { width, height, quality: QUALITY_HIGH })))
      return "webcodecs";
  } catch {
    // WebCodecs nejsou k dispozici
  }
  return (await invoke<boolean>("video_ffmpeg_available").catch(() => false)) ? "ffmpeg" : null;
}

/** Vykreslí a uloží celé video do `path`; `progress` dostává 0–1, `cancelled` přeruší práci. */
export async function render(
  scene: Scene,
  path: string,
  how: Exclude<Encoder, null>,
  progress: (p: number) => void,
  cancelled: () => boolean,
  music: Music = "none",
): Promise<boolean> {
  const canvas = document.createElement("canvas");
  canvas.width = scene.width;
  canvas.height = scene.height;
  const g = canvas.getContext("2d", { alpha: false })!;
  const frames = Math.ceil(scene.duration * FPS);
  const tick = () => new Promise((r) => setTimeout(r, 0));

  if (how === "webcodecs") {
    const { AudioBufferSource, BufferTarget, CanvasSource, Mp4OutputFormat, Output, QUALITY_HIGH, canEncodeAudio } = await import("mediabunny");
    const output = new Output({ format: new Mp4OutputFormat({ fastStart: "in-memory" }), target: new BufferTarget() });
    const source = new CanvasSource(canvas, { codec: "avc", quality: QUALITY_HIGH, keyFrameInterval: 2 });
    output.addVideoTrack(source, { frameRate: FPS });
    let sound: AudioBufferSource | null = null;
    let song: AudioBuffer | null = null;
    if (music !== "none") {
      // AAC je nejrozšířenější; kde ho okno neumí, zkusí se Opus. Bez zvuku video nevznikne potichu.
      let codec: "aac" | "opus" | null = null;
      for (const c of ["aac", "opus"] as const) {
        if (await canEncodeAudio(c).catch(() => false)) {
          codec = c;
          break;
        }
      }
      if (!codec) throw new Error(noAudioEncoder);
      song = await renderMusic(music, scene.duration);
      sound = new AudioBufferSource({ codec, bitrate: 128_000 });
      output.addAudioTrack(sound);
    }
    await output.start();
    if (sound && song) await sound.add(song);
    for (let n = 0; n < frames; n++) {
      if (cancelled()) {
        await output.cancel();
        return false;
      }
      scene.draw(g, n / FPS);
      await source.add(n / FPS, 1 / FPS);
      if (n % 10 === 0) {
        progress(n / frames);
        await tick();
      }
    }
    await output.finalize();
    const data = new Uint8Array((output.target as BufferTarget).buffer!);
    await invoke("video_save", data, { headers: { path: encodeURIComponent(path) } });
    progress(1);
    return true;
  }

  if (music !== "none") {
    const wav = toWav(await renderMusic(music, scene.duration));
    await invoke("video_ffmpeg_audio", wav);
  }
  await invoke("video_ffmpeg_start", { path, fps: FPS });
  try {
    for (let n = 0; n < frames; n++) {
      if (cancelled()) {
        await invoke("video_ffmpeg_finish", { cancel: true });
        return false;
      }
      scene.draw(g, n / FPS);
      const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, "image/jpeg", 0.92));
      if (!blob) throw new Error("JPEG");
      await invoke("video_ffmpeg_frame", new Uint8Array(await blob.arrayBuffer()));
      if (n % 10 === 0) progress(n / frames);
    }
  } catch (e) {
    await invoke("video_ffmpeg_finish", { cancel: true }).catch(() => {});
    throw e;
  }
  await invoke("video_ffmpeg_finish", { cancel: false });
  progress(1);
  return true;
}
