// Obličeje osob na fotce (příkazy `media_faces`, `media_set_face`).
import { invoke } from "@tauri-apps/api/core";
import type { Edited, PersonRef } from "$lib/types";

/** Rámeček obličeje jako zlomky šířky a výšky obrázku (0–1). */
export interface FaceRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface FaceTag {
  person: PersonRef;
  rect: FaceRect;
}

export interface DetectedFace {
  rect: FaceRect;
  /** Jistota 0–1. */
  score: number;
}

/** Nejdelší strana obrázku pro hledání obličejů (jako `MAX_SIDE` v jádře). */
export const DETECT_SIDE = 1024;

export const faces = {
  list: (media: number) => invoke<FaceTag[]>("media_faces", { media }),
  set: (media: number, person: number, rect: FaceRect | null) =>
    invoke<Edited<null>>("media_set_face", { media, person, rect }),
  /** Návrhy obličejů: obrázek se načte, zmenší a body RGBA se pošlou jádru. */
  detect: async (url: string): Promise<DetectedFace[]> => (await look(url, DETECT_SIDE)).faces,
  look,
};

/** Obličeje na obrázku zmenšeném na stranu nejvýš `side` a poměr stran obrázku (šířka ku výšce). */
async function look(url: string, side: number): Promise<{ faces: DetectedFace[]; ratio: number }> {
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.src = url;
  await img.decode();
  const scale = Math.min(1, side / Math.max(img.naturalWidth, img.naturalHeight));
  const width = Math.max(1, Math.round(img.naturalWidth * scale));
  const height = Math.max(1, Math.round(img.naturalHeight * scale));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const g = canvas.getContext("2d", { willReadFrequently: true })!;
  g.drawImage(img, 0, 0, width, height);
  const data = new Uint8Array(g.getImageData(0, 0, width, height).data.buffer);
  const found = await invoke<DetectedFace[]>("media_detect_faces", data, {
    headers: { width: String(width), height: String(height) },
  });
  return { faces: found, ratio: img.naturalWidth / img.naturalHeight };
}

/** Překryv dvou rámečků (průnik / sjednocení). */
export function overlap(a: FaceRect, b: FaceRect): number {
  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
  const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
  if (w <= 0 || h <= 0) return 0;
  const inter = w * h;
  return inter / (a.w * a.h + b.w * b.h - inter);
}

/** Nejmenší rámeček (zlomek strany), menší tah se bere jako kliknutí. */
export const MIN_SIZE = 0.02;

/** Rámeček ze dvou bodů tahu, oříznutý na obrázek. */
export function rectFrom(ax: number, ay: number, bx: number, by: number): FaceRect {
  const clamp = (v: number) => Math.min(1, Math.max(0, v));
  const x1 = clamp(Math.min(ax, bx));
  const y1 = clamp(Math.min(ay, by));
  const x2 = clamp(Math.max(ax, bx));
  const y2 = clamp(Math.max(ay, by));
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}
