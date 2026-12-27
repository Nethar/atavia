// Dlouhá práce v jádru s ukazatelem postupu a tlačítkem Zrušit (ukládání webu, kniha rodu).
// Okno s ukazatelem je `WorkWindow.svelte`, na straně programu `features/progress.rs`.
import { Channel, invoke } from "@tauri-apps/api/core";

/** Co se právě dělá a hotový díl celé práce (0 až 1). */
export interface WorkProgress<Step extends string> { step: Step; part: number }

/** Co příkaz potřebuje k hlášení postupu a ke zrušení. */
export type Track<Step extends string> = { job: number; progress: Channel<WorkProgress<Step>> };

export class Work<Step extends string> {
  /** Postup práce; null = nic neběží. */
  progress = $state<WorkProgress<Step> | null>(null);
  #cancelled = $state(false);
  #job = 0;
  #first: Step;

  /** `first` je krok, kterým práce začíná. */
  constructor(first: Step) {
    this.#first = first;
  }

  /** Rozepsaný soubor nebo složka nesmí zůstat napůl, zápis na disk se proto už nepřerušuje. */
  get cancellable() {
    return !this.#cancelled && this.progress?.step !== "write";
  }

  async run<T>(f: (track: Track<Step>) => Promise<T>): Promise<T> {
    this.#cancelled = false;
    this.progress = { step: this.#first, part: 0 };
    this.#job = 1 + Math.floor(Math.random() * 0xfffffffe);
    const channel = new Channel<WorkProgress<Step>>();
    // opožděná zpráva už nesmí ukazatel znovu ukázat
    channel.onmessage = (p) => this.progress && (this.progress = p);
    try {
      return await f({ job: this.#job, progress: channel });
    } finally {
      this.progress = null;
    }
  }

  cancel = () => {
    if (!this.cancellable) return;
    this.#cancelled = true;
    invoke("cancel_work", { job: this.#job });
  };
}
