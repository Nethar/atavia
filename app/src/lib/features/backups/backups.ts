// Zálohy rodokmenů z jádra (`list_all_backups`, viz safety.rs).

export type BackupsTab = "changes" | "backups";

export interface BackupInfo {
  path: string;
  /** UTC, `YYYY-MM-DD HH:MM:SS`. */
  created: string;
  size: number;
  before_restore: boolean;
  /** Proč byl stav odložený („před obnovením“). */
  label: string;
  /** Jak se rodokmen jmenoval, když je záloha z doby před přejmenováním. */
  former: string | null;
}

/** Zálohy jednoho rodokmenu. */
export interface TreeBackups {
  dir: string;
  name: string;
  /** Kde rodokmen byl, pokud si to program pamatuje. */
  path: string | null;
  /** Soubor na známém místě je. */
  exists: boolean;
  /** Složka známého místa je dostupná. */
  folder: boolean;
  backups: BackupInfo[];
}

/** Čas zálohy (uložený v UTC). */
export const backupDate = (created: string) => new Date(created.replace(" ", "T") + "Z");

/** Zálohy po dnech, od nejnovějšího. */
export function byDay(list: BackupInfo[]): BackupInfo[][] {
  const days: BackupInfo[][] = [];
  for (const b of list) {
    const last = days[days.length - 1];
    if (last && backupDate(last[0].created).toDateString() === backupDate(b.created).toDateString()) last.push(b);
    else days.push([b]);
  }
  return days;
}
