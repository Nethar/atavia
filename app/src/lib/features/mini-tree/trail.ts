/** Historie procházení karet z hlavního okna (stejná jako tlačítka Zpět/Vpřed v horní liště). */
export interface Trail {
  ids: number[];
  pos: number;
  back: () => void;
  forward: () => void;
  /** Skok na osobu v historii (index do `ids`). */
  jump: (index: number) => void;
}
