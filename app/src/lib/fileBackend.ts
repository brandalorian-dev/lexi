// The disk and the system's file dialogs, through Tauri.

import { open, save } from "@tauri-apps/plugin-dialog";
import { call, needsApp } from "./backend";
import type { FileBackend, Version } from "./files";

const FILTERS = [
  { name: "Markdown", extensions: ["md", "markdown"] },
  { name: "All files", extensions: ["*"] },
];

export const tauriFiles: FileBackend = {
  read: (path) => call("read_file", { path }),
  write: (path, text, expect) => call<Version>("write_file", { path, text, expect }),
  check: (path, version) => call("check_file", { path, version }),
  findSame: (paths, version) => call("find_same", { paths, version }),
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
