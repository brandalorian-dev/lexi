// Calls to the backend (app/src-tauri), with its errors as `FileError`.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { FileError, type FileErrorKind } from "./files";

export async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  needsApp();
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    const { kind, message } = (error ?? {}) as { kind?: FileErrorKind; message?: string };
    throw new FileError(kind ?? "other", message ?? String(error));
  }
}

/** In a plain browser (Vite's server) there is no disk. */
export function needsApp(): void {
  if (!isTauri()) throw new FileError("other", "Files can be opened and saved only in the Lexi app.");
}
