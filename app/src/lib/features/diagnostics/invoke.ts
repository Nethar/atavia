// Volání jádra se zápisem do posledních akcí. Vite sem přesměruje každý import
// `@tauri-apps/api/core` z kódu programu (viz vite.config.js), takže se jinde nic nemění.
import { Channel, invoke as call, type InvokeArgs, type InvokeOptions } from "@tauri-apps/api/core";
import { commandStarted } from "./log";

export * from "@tauri-apps/api/core";

export async function invoke<T>(cmd: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> {
  // doplňky (výběr souboru …) čekají na uživatele
  if (cmd.startsWith("plugin:")) return call<T>(cmd, args, options);
  const ownProgress = !!args && Object.values(args).some((a) => a instanceof Channel);
  const done = commandStarted(cmd, ownProgress);
  try {
    const result = await call<T>(cmd, args, options);
    done();
    return result;
  } catch (e) {
    done((e as { code?: string } | null)?.code ?? "?");
    throw e;
  }
}
