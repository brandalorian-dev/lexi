<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { flushSync, onMount } from "svelte";
  import AskDialog from "./lib/AskDialog.svelte";
  import { readClipboard } from "./lib/clipboardBackend";
  import {
    COMMANDS,
    FILE_COMMANDS,
    isAvailable,
    TYPING_AIDS,
    UNDO_OPERATION,
    ZOOM_IN,
    ZOOM_OUT,
    ZOOM_RESET,
    type CommandContext,
  } from "./lib/commands";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import { engineVersion, loadEngine } from "./lib/engine";
  import DebugPanel from "./lib/editor/DebugPanel.svelte";
  import Editor from "./lib/editor/Editor.svelte";
  import { OpenDocument } from "./lib/editor/document";
  import { NO_STATS, type EditorView, type ViewStats } from "./lib/editor/view";
  import Explorer from "./lib/Explorer.svelte";
  import FindBar from "./lib/FindBar.svelte";
  import { tauriFiles } from "./lib/fileBackend";
  import { NO_FILE, windowTitle, type FileState, type News } from "./lib/files";
  import { handleKey, keepsContextMenu, keepsMiddlePaste, placeOf } from "./lib/shortcuts";
  import MoveDialog from "./lib/MoveDialog.svelte";
  import NewProjectDialog from "./lib/NewProjectDialog.svelte";
  import PickingNotice from "./lib/PickingNotice.svelte";
  import { findItem, placeIn } from "./lib/project";
  import { tauriProjects } from "./lib/projectBackend";
  import { NO_PROJECTS, Projects, type ProjectsState } from "./lib/projects";
  import { forgetCopy, foundCopies, tauriCopies, type FoundCopy } from "./lib/recovery";
  import RecoveryDialog from "./lib/RecoveryDialog.svelte";
  import { settings } from "./lib/settingsState.svelte";
  import StartScreen from "./lib/StartScreen.svelte";
  import StylePanel from "./lib/StylePanel.svelte";
  import TabBar from "./lib/TabBar.svelte";
  import { NO_TABS, Tabs, type TabsState } from "./lib/tabs";
  import { THEME_PREFERENCES, type ThemePreference } from "./lib/theme";
  import { themeState } from "./lib/themeState.svelte";
  import Toolbar from "./lib/Toolbar.svelte";

  const labels: Record<ThemePreference, string> = {
    system: "System",
    light: "Light",
    dark: "Dark",
  };

  const NEWS: Record<News, string> = {
    readAgain: "Read again, as another program changed the file",
    followed: "Another program moved or renamed the file",
    restored: "Restored after a crash, and not saved yet",
  };

  /** The WebAssembly engine version once it has loaded, or the load error. */
  let engine = $state("loading");
  let view: EditorView | undefined = $state();
  // Raw, and the style on its own, so that the style panel hears of a change of style
  // and not of every key press: it drops its message then.
  let stats: ViewStats = $state.raw(NO_STATS);
  const style = $derived(stats.style);
  let tabs: Tabs<OpenDocument> | undefined = $state.raw();
  let tabsState: TabsState = $state.raw(NO_TABS);
  /** The file that is shown, if there is one. */
  const shownFile = $derived(tabsState.active?.file ?? null);
  let projects: Projects | undefined = $state.raw();
  let projectsState: ProjectsState = $state.raw(NO_PROJECTS);
  /** What was named at start has been opened, or nothing was. */
  let started = $state(false);
  let askDialog: AskDialog;
  let newProjectDialog: NewProjectDialog;
  let moveDialog: MoveDialog;
  let recoveryDialog: RecoveryDialog;
  let undoButton: HTMLButtonElement | undefined = $state();
  let toolbar: Toolbar;
  let contextMenu: ContextMenu;
  let findBar: FindBar;
  let debugShown = $state(false);

  const commandContext: CommandContext = {
    get view() {
      return shownFile ? view : undefined;
    },
    get file() {
      if (!tabs || !projects) return undefined;
      const [t, p] = [tabs, projects];
      /** The user goes on, so what went wrong with a project before is read. */
      const goOn = (run: () => Promise<void>) => (): Promise<void> => {
        p.dismissMessage();
        return run();
      };
      return {
        // In a project it asks for the name in the tree.
        newFile: () => p.newFile(),
        open: goOn(() => t.open()),
        save: goOn(() => t.save()),
        saveAs: goOn(() => t.saveAs()),
        closeTab: goOn(() => t.closeTab()),
        nextTab: goOn(() => t.nextTab()),
        previousTab: goOn(() => t.previousTab()),
      };
    },
    get projects() {
      if (!projects) return undefined;
      const p = projects;
      return {
        isOpen: projectsState.project !== null,
        create: () => void newProjectDialog.open(),
        pick: () => p.pick(),
        close: () => p.close(),
      };
    },
    get explorer() {
      if (!projects || !projectsState.project) return undefined;
      const p = projects;
      return {
        possible: p.possible,
        newFolder: () => p.newFolder(),
        rename: () => p.rename(),
        moveTo: () => {
          const { names, folders, move } = p.moving;
          moveDialog.open(names, folders, (folder) => void move(folder));
        },
        moveUp: () => p.step("up"),
        moveDown: () => p.step("down"),
        archive: () => p.archive(),
        restore: () => p.restore(),
        remove: () => p.remove(),
        sort: () => p.sort(),
        canUndo: projectsState.last !== null,
        // The button goes, so its focus must go somewhere. A click leaves the focus alone.
        undo: () => p.undo(document.activeElement !== undoButton),
      };
    },
    get selection() {
      return stats.selection;
    },
    paste: (plain) => void pasteFromClipboard(plain),
    zoom: (change) => settings.changeZoom(change),
    find: (replace) => void findBar.open(replace),
    findNext: (direction) => void findBar.next(direction),
    get typingAids() {
      return settings.typingAids;
    },
    toggleTypingAids: () => settings.toggleTypingAids(),
    focusToolbar: () => toolbar.focus(),
    toggleDebugPanel: () => (debugShown = !debugShown),
  };

  /** The engine has loaded: open what was named at start, or show the start screen. */
  async function onReady(ready: EditorView): Promise<void> {
    const opened = new Tabs<OpenDocument>(
      ready,
      () => new OpenDocument(),
      tauriFiles,
      (question) => askDialog.ask(question),
      (state) => {
        const uncover = tabsState.picking && !state.picking;
        const switched = tabsState.active?.id !== state.active?.id;
        tabsState = state;
        // At once, so that the page can take the focus back.
        if (uncover || switched) flushSync();
        // A notice above the page came or went with the other file, and moved the text.
        if (switched) ready.returnToPlace();
        projects?.tabsChanged(state);
      },
      isTauri()
        ? tauriCopies((path) => {
            const root = projectsState.project?.root ?? null;
            return root === null || path === null || placeIn(root, path) !== null ? root : null;
          })
        : undefined,
    );
    view = ready;
    tabs = opened;
    projects = new Projects(
      opened,
      tauriProjects,
      (question) => askDialog.ask(question),
      (state) => (projectsState = state),
    );
    const named = isTauri()
      ? await invoke<{ project: string | null; file: string | null }>("startup")
      : { project: null, file: null };
    await projects.start(named);
    started = true;
    if (!isTauri()) return;
    const found = await foundCopies().catch((error: unknown) => {
      console.error("lexi: the copies from before a crash could not be read", error);
      return [];
    });
    if (found.length > 0) recoveryDialog.open(found);
  }

  /** In its project, unless something else is open. */
  async function restore(copy: FoundCopy): Promise<boolean> {
    const isNothingOpen = !projectsState.project && tabsState.tabs.length === 0;
    if (copy.root !== null && isNothingOpen) await projects?.open(copy.root);
    return (await tabs?.restoreCopy(copy)) ?? false;
  }

  $effect(() => view?.setZoom(settings.zoom / 100));
  $effect(() => {
    if (view) view.typingAids = settings.typingAids;
  });

  /** Each on its own, so that none hides that a file is not being saved. */
  const messages = $derived(
    [
      { from: "project", text: projectsState.message, dismiss: () => projects?.dismissMessage() },
      { from: "file", text: tabsState.message ?? shownFile?.message, dismiss: () => tabs?.dismissMessage() },
    ].filter((m) => m.text),
  );

  /** What a file is called: in a project as the Explorer shows it. */
  function nameOf({ path, name }: FileState): string {
    const { project } = projectsState;
    const place = project && path !== null ? placeIn(project.root, path) : null;
    return (project && place !== null && findItem(project.items, place)?.name) || name;
  }

  const title = $derived(
    windowTitle(shownFile && { ...shownFile, name: nameOf(shownFile) }, projectsState.project?.name),
  );
  $effect(() => {
    document.title = title;
    if (isTauri()) getCurrentWindow().setTitle(title).catch(console.error);
  });

  function onKeyDown(e: KeyboardEvent): void {
    // Behind a dialog nothing may happen.
    const commands = document.querySelector("dialog[open]") ? [] : COMMANDS;
    if (handleKey(e, commands, commandContext, placeOf(e.target, view?.element))) e.preventDefault();
  }

  async function pasteFromClipboard(plain: boolean): Promise<void> {
    const opened = view?.opened;
    try {
      const { html, text } = await readClipboard();
      // Not into a document opened since.
      if (view && view.opened === opened) view.paste({ html: plain ? "" : html, text });
    } catch (error) {
      console.error("lexi: the clipboard could not be read", error);
    }
  }

  /**
   * WebKitGTK pastes the text selected with the mouse when the middle button is let go,
   * into whatever has the focus. Only a click in the page or in a field asks for that.
   */
  function onMouseUp(e: MouseEvent): void {
    if (e.button === 1 && !keepsMiddlePaste(e.target, view?.element)) e.preventDefault();
  }

  function onContextMenu(e: MouseEvent): void {
    if (keepsContextMenu(e.target)) return;
    e.preventDefault();
    if (!view || view.composing || placeOf(e.target, view.element) !== "page") return;
    const { x, y } = view.menuPlace(e);
    void contextMenu.open(x, y);
  }

  $effect(() => {
    document.documentElement.dataset.theme = themeState.theme;
  });

  onMount(() => {
    let stop: (() => void) | undefined;
    let stopClose: (() => void) | undefined;
    let stopWatch: (() => void) | undefined;
    themeState.start().then((s) => (stop = s));
    if (isTauri()) {
      invoke<boolean>("debug_panel_wanted")
        .then((wanted) => (debugShown ||= wanted))
        .catch(console.error);
      listen("project-changed", () => void projects?.diskChanged()).then((s) => (stopWatch = s), console.error);
      const win = getCurrentWindow();
      win
        .onCloseRequested(async (e) => {
          if (tabs && !(await tabs.mayClose(async () => projects?.keep()))) e.preventDefault();
        })
        .then((s) => (stopClose = s), console.error);
    }
    loadEngine()
      .then(() => (engine = engineVersion()))
      .catch((error: unknown) => (engine = `failed: ${String(error)}`))
      // Tells the backend the interface and the engine have loaded (used by the
      // CI smoke test, which fails if the engine did not load).
      .then(() => isTauri() && invoke("frontend_ready", { engine }))
      .catch(console.error);
    return () => {
      stop?.();
      stopClose?.();
      stopWatch?.();
      projects?.destroy();
      tabs?.destroy();
    };
  });
</script>

<!-- Not every change on disk is told of: on a network drive, or outside a project. -->
<svelte:window
  onkeydown={onKeyDown}
  onmouseup={onMouseUp}
  oncontextmenu={onContextMenu}
  onblur={() => void projects?.keep()}
  onfocus={() => projects?.windowFocused()}
/>

<div class="shell">
  <header class="header">
    <div class="file-commands">
      <span class="app-name">Lexi</span>
      {#each FILE_COMMANDS as command (command.name)}
        <button
          type="button"
          title={command.keys[0]}
          disabled={!isAvailable(command, commandContext)}
          onclick={() => command.run(commandContext)}
        >
          {command.label}
        </button>
      {/each}
    </div>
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

  <div class="formatting">
    <Toolbar bind:this={toolbar} context={commandContext} />
    <FindBar bind:this={findBar} {view} found={stats.find} revision={stats.revision} />
  </div>

  <nav class="pane explorer" aria-label="Project Explorer">
    <Explorer
      projects={projectsState}
      context={commandContext}
      onselect={(path, how) => projects?.select(path, how)}
      ontoggle={(path) => projects?.toggle(path)}
      onopen={(item, stays) => void projects?.openItem(item, stays)}
      onname={(name, away) => void projects?.finishNaming(name, away)}
      oncancelname={(away) => projects?.cancelNaming(away)}
      onmenu={(open) => projects?.holdSelection(open)}
      ondrag={(dragging) => projects?.holdSelection(dragging)}
      ondrop={(to) => void projects?.moveTo(to)}
    />
  </nav>

  <main class="main">
    <TabBar
      tabs={tabsState.tabs}
      active={tabsState.active}
      {nameOf}
      onshow={(id) => {
        projects?.dismissMessage();
        void tabs?.show(id);
      }}
      onclose={(id) => void tabs?.closeTab(id)}
      onkeep={(id) => tabs?.keep(id)}
      onmove={(id, index) => tabs?.move(id, index)}
      endInput={async () => {
        if (!view?.composing) return;
        await view.finishComposition();
        view.focus();
      }}
    />
    <div class="pane desk">
      <div class="document">
        {#if shownFile?.conflict}
          <div class="notice" role="alert">
            <span>
              {shownFile.name}
              {shownFile.conflict === "changed" ? "was changed by another program." : "was moved or deleted."}
              Your changes are not being saved.
            </span>
            <button type="button" onclick={() => tabs?.resolve()}>Choose what to do…</button>
          </div>
        {/if}
        {#each messages as { from, text, dismiss } (from)}
          <div class="notice" role="alert">
            <span>{text}</span>
            <button type="button" onclick={dismiss}>Close</button>
          </div>
        {/each}
        <DebugPanel {view} {stats} file={tabs} fileState={shownFile ?? NO_FILE} shown={debugShown} />
        {#if started && !projectsState.project && tabsState.tabs.length === 0}
          <StartScreen
            projects={projectsState}
            context={commandContext}
            onopen={(root) => void projects?.open(root)}
            onforget={(root) => void projects?.forget(root)}
          />
        {:else if started && !shownFile}
          <p class="nothing">
            No file is open. {projectsState.project ? "Choose one in the project on the left. " : ""}{#each FILE_COMMANDS.slice(0, 2) as command, i (command.name)}{i > 0 ? " and " : ""}<kbd
                >{command.keys[0]}</kbd
              > {command.name === "newFile" ? "starts a new one" : "opens one"}{/each}.
          </p>
        {/if}
        <Editor onready={onReady} bind:stats />
      </div>
    </div>
  </main>

  <aside class="pane information" aria-label="Information">
    <h2>Information</h2>
    <StylePanel view={shownFile ? view : undefined} {style} />
    <p class="muted">Metadata and vocabulary appear here.</p>
  </aside>

  <footer class="status-bar">
    <span class="path" title={shownFile?.path}>
      {shownFile ? (shownFile.path ?? "Not saved to a file yet") : "No file is open"}{shownFile?.dirty ? " · Unsaved changes" : ""}
    </span>
    <!-- Both always there, so that screen readers notice when something comes in. -->
    <span class="news" role="status">{shownFile?.news ? NEWS[shownFile.news] : ""}</span>
    <span class="last" role="status">
      {#if projectsState.last}
        <span class="what" title={projectsState.last.text}>{projectsState.last.text}</span>
        ·
        <button
          type="button"
          bind:this={undoButton}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => UNDO_OPERATION.run(commandContext)}>{UNDO_OPERATION.label}</button
        >
      {/if}
    </span>
    <span>Words: 0</span>
    <span class="muted">Engine {engine}</span>
    <button
      type="button"
      class="typing-aids"
      role="switch"
      aria-checked={settings.typingAids}
      aria-label={TYPING_AIDS.label}
      title={TYPING_AIDS.label}
      onmousedown={(e) => e.preventDefault()}
      onclick={() => TYPING_AIDS.run(commandContext)}
    >
      Smart punctuation: {settings.typingAids ? "on" : "off"}
    </button>
    <span class="zoom" role="group" aria-label="Zoom">
      {#each [ZOOM_OUT, ZOOM_RESET, ZOOM_IN] as command (command.name)}
        <button
          type="button"
          aria-label={command === ZOOM_RESET ? `${command.label}, now ${settings.zoom}%` : command.label}
          title={`${command.label} (${command.keys[0]})`}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => command.run(commandContext)}
        >
          {command === ZOOM_OUT ? "−" : command === ZOOM_IN ? "+" : `${settings.zoom}%`}
        </button>
      {/each}
    </span>
  </footer>
</div>

<AskDialog bind:this={askDialog} />
<NewProjectDialog
  bind:this={newProjectDialog}
  {projects}
  onmade={(root, first) => void projects?.open(root, first)}
/>
<MoveDialog bind:this={moveDialog} />
<RecoveryDialog
  bind:this={recoveryDialog}
  ask={(question) => askDialog.ask(question)}
  onrestore={restore}
  onforget={(copy) => forgetCopy(copy.key)}
  onclosed={() => shownFile && view?.focus()}
/>
<ContextMenu bind:this={contextMenu} context={commandContext} />
{#if tabsState.picking || projectsState.picking}
  <PickingNotice />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: minmax(180px, 240px) 1fr minmax(200px, 280px);
    grid-template-rows: auto auto 1fr auto;
    grid-template-areas:
      "header header header"
      "formatting formatting formatting"
      "explorer main information"
      "status status status";
    height: 100vh;
  }

  .formatting {
    grid-area: formatting;
  }

  .header {
    grid-area: header;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.4rem 0.75rem;
    background: var(--chrome);
    border-bottom: 1px solid var(--border);
  }

  .app-name {
    font-weight: 600;
    margin-right: 0.5rem;
  }

  .file-commands {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }

  .file-commands button,
  .notice button {
    font: inherit;
    font-size: 0.85rem;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
    cursor: pointer;
  }

  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    box-sizing: border-box;
    width: 100%;
    max-width: 8.5in;
    margin: 0 auto;
    padding: 0.4rem 0.75rem;
    background: var(--paper);
    border: 1px solid #b3261e;
    border-radius: 6px;
  }

  .notice button {
    flex-shrink: 0;
  }

  .news {
    flex-shrink: 0;
    color: var(--text);
  }

  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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

  .main {
    grid-area: main;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .desk {
    flex: 1;
    background: var(--desk);
    padding: 2rem 1rem;
  }

  .nothing {
    margin: 4rem auto;
    color: var(--muted);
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

  .zoom {
    display: flex;
  }

  .last {
    display: flex;
    gap: 0.3rem;
    /* The path gives way first. */
    flex-shrink: 0;
    max-width: 50%;
    white-space: nowrap;
  }

  .last .what {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .last button {
    padding: 0;
    text-decoration: underline;
  }

  .last button,
  .typing-aids,
  .zoom button {
    font: inherit;
    padding: 0 0.4rem;
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font-variant-numeric: tabular-nums;
  }

  .last button:hover,
  .typing-aids:hover,
  .zoom button:hover {
    color: var(--text);
  }

  .status-bar {
    grid-area: status;
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.2rem 0.75rem;
    font-size: 0.8rem;
    color: var(--muted);
    background: var(--chrome);
    border-top: 1px solid var(--border);
  }
</style>
