// The system's clipboard, through Tauri: for the menu, as a webview gives a page the
// clipboard only when the user presses its own paste keys.

import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Pasted } from "./editor/clipboard";

export async function readClipboard(): Promise<Pasted> {
  // In a plain browser (Vite's server) only the keys paste.
  if (!isTauri()) return { html: "", text: "" };
  const { html, text } = await invoke<{ html: string | null; text: string | null }>("read_clipboard");
  return { html: html ?? "", text: text ?? "" };
}
