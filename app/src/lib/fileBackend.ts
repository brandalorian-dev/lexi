// The disk and the system's file dialogs, through Tauri.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { FileError, type FileBackend, type FileErrorKind, type Version } from "./files";

const FILTERS = [
  { name: "Markdown", extensions: ["md", "markdown"] },
  { name: "All files", extensions: ["*"] },
];

async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    const { kind, message } = (error ?? {}) as { kind?: FileErrorKind; message?: string };
    throw new FileError(kind ?? "other", message ?? String(error));
  }
}

/** In a plain browser (Vite's server) there is no disk. */
function needsApp(): void {
  if (!isTauri()) throw new FileError("other", "Files can be opened and saved only in the Lexi app.");
}

export const tauriFiles: FileBackend = {
  read: (path) => call("read_file", { path }),
  write: (path, text, expect) => call<Version>("write_file", { path, text, expect }),
  check: (path, version) => call("check_file", { path, version }),
  identity: (path) => call("file_identity", { path }),
  async pickOpen() {
    needsApp();
    return open({ title: "Open", filters: FILTERS, multiple: false, directory: false });
  },
  async pickSave(suggested) {
    needsApp();
    return save({ title: "Save As", filters: FILTERS, defaultPath: suggested });
  },
};
