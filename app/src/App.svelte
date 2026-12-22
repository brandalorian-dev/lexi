<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { COMMANDS, type CommandContext } from "./lib/commands";
  import { engineVersion, loadEngine } from "./lib/engine";
  import DebugPanel from "./lib/editor/DebugPanel.svelte";
  import Editor from "./lib/editor/Editor.svelte";
  import { NO_STATS, type EditorView, type ViewStats } from "./lib/editor/view";
  import { handleKey, keepsContextMenu } from "./lib/shortcuts";
  import { THEME_PREFERENCES, type ThemePreference } from "./lib/theme";
  import { themeState } from "./lib/themeState.svelte";

  const labels: Record<ThemePreference, string> = {
    system: "System",
    light: "Light",
    dark: "Dark",
  };

  /** The WebAssembly engine version once it has loaded, or the load error. */
  let engine = $state("loading");
  let view: EditorView | undefined = $state();
  let stats: ViewStats = $state(NO_STATS);
  let debugShown = $state(false);

  const commandContext: CommandContext = {
    get view() {
      return view;
    },
    toggleDebugPanel: () => (debugShown = !debugShown),
  };

  function onKeyDown(e: KeyboardEvent): void {
    const inPage = e.target instanceof Node && (view?.element.contains(e.target) ?? false);
    if (handleKey(e, COMMANDS, commandContext, inPage)) e.preventDefault();
  }

  function onContextMenu(e: MouseEvent): void {
    if (!keepsContextMenu(e.target)) e.preventDefault();
  }

  $effect(() => {
    document.documentElement.dataset.theme = themeState.theme;
  });

  onMount(() => {
    let stop: (() => void) | undefined;
    themeState.start().then((s) => (stop = s));
    if (isTauri()) {
      invoke<boolean>("debug_panel_wanted")
        .then((wanted) => (debugShown ||= wanted))
        .catch(console.error);
    }
    loadEngine()
      .then(() => (engine = engineVersion()))
      .catch((error: unknown) => (engine = `failed: ${String(error)}`))
      // Tells the backend the interface and the engine have loaded (used by the
      // CI smoke test, which fails if the engine did not load).
      .then(() => isTauri() && invoke("frontend_ready", { engine }))
      .catch(console.error);
    return () => stop?.();
  });
</script>

<svelte:window onkeydown={onKeyDown} oncontextmenu={onContextMenu} />

<div class="shell">
  <header class="toolbar">
    <span class="app-name">Lexi</span>
    <div class="theme-choice" role="radiogroup" aria-label="Theme">
      {#each THEME_PREFERENCES as preference (preference)}
        <button
          type="button"
          role="radio"
          aria-checked={themeState.preference === preference}
          onclick={() => themeState.choose(preference)}
        >
          {labels[preference]}
        </button>
      {/each}
    </div>
  </header>

  <nav class="pane explorer" aria-label="Project Explorer">
    <h2>Project</h2>
    <ul>
      <li>Publications</li>
      <li>Compendium</li>
      <li>Research</li>
      <li>Archive</li>
    </ul>
  </nav>

  <main class="pane main">
    <div class="document">
      <DebugPanel {view} {stats} shown={debugShown} />
      <Editor bind:view bind:stats />
    </div>
  </main>

  <aside class="pane information" aria-label="Information">
    <h2>Information</h2>
    <p class="muted">Metadata and vocabulary appear here.</p>
  </aside>

  <footer class="status-bar">
    <span>No file open</span>
    <span>Words: 0</span>
    <span class="muted">Engine {engine}</span>
  </footer>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: minmax(180px, 240px) 1fr minmax(200px, 280px);
    grid-template-rows: auto 1fr auto;
    grid-template-areas:
      "toolbar toolbar toolbar"
      "explorer main information"
      "status status status";
    height: 100vh;
  }

  .toolbar {
    grid-area: toolbar;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.4rem 0.75rem;
    background: var(--chrome);
    border-bottom: 1px solid var(--border);
  }

  .app-name {
    font-weight: 600;
  }

  .theme-choice {
    display: flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }

  .theme-choice button {
    font: inherit;
    font-size: 0.85rem;
    padding: 0.2rem 0.7rem;
    border: none;
    background: transparent;
    color: var(--text);
    cursor: pointer;
  }

  .theme-choice button[aria-checked="true"] {
    background: var(--accent);
    color: var(--accent-text);
  }

  .pane {
    overflow: auto;
    padding: 0.75rem;
  }

  .pane h2 {
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--muted);
    margin: 0 0 0.5rem;
  }

  .explorer {
    grid-area: explorer;
    background: var(--chrome);
    border-right: 1px solid var(--border);
  }

  .explorer ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .explorer li {
    padding: 0.2rem 0.25rem;
  }

  .main {
    grid-area: main;
    background: var(--desk);
    padding: 2rem 1rem;
  }

  .document {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .information {
    grid-area: information;
    background: var(--chrome);
    border-left: 1px solid var(--border);
  }

  .muted {
    color: var(--muted);
  }

  .status-bar {
    grid-area: status;
    display: flex;
    justify-content: space-between;
    padding: 0.2rem 0.75rem;
    font-size: 0.8rem;
    color: var(--muted);
    background: var(--chrome);
    border-top: 1px solid var(--border);
  }
</style>
