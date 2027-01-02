<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { flushSync, onMount, tick, untrack } from "svelte";
  import AboutDialog from "./lib/AboutDialog.svelte";
  import AskDialog from "./lib/AskDialog.svelte";
  import { readClipboard } from "./lib/clipboardBackend";
  import {
    ABOUT,
    DETAILS,
    SETTINGS,
    COMMANDS,
    FILE_COMMANDS,
    isAvailable,
    LAYOUT_COMMANDS,
    TYPING_AIDS,
    DISMISS_OPERATION,
    LEAVE_LINKS,
    UPDATE_LINKS,
    UNDO_OPERATION,
    ZOOM_IN,
    ZOOM_OUT,
    ZOOM_RESET,
    type CommandContext,
  } from "./lib/commands";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import { engineVersion, loadEngine, type StyleValues } from "./lib/engine";
  import DebugPanel from "./lib/editor/DebugPanel.svelte";
  import { OpenDocument } from "./lib/editor/document";
  import { NO_STATS, type EditorView, type ViewStats } from "./lib/editor/view";
  import Explorer from "./lib/Explorer.svelte";
  import FindBar from "./lib/FindBar.svelte";
  import Half from "./lib/Half.svelte";
  import { tauriFiles } from "./lib/fileBackend";
  import { NO_FILE, windowTitle, type FileState, type News } from "./lib/files";
  import { handleKey, keepsContextMenu, keepsMiddlePaste, placeOf } from "./lib/shortcuts";
  import MoveDialog from "./lib/MoveDialog.svelte";
  import NewProjectDialog from "./lib/NewProjectDialog.svelte";
  import PickingNotice from "./lib/PickingNotice.svelte";
  import PaneEdge from "./lib/PaneEdge.svelte";
  import { focusFirst, goToPane, isDisplayed, type Pane } from "./lib/panes";
  import { canOpen, findItem, fullPath, leftNotice, placeIn, type LinksLeft, type ProjectItem } from "./lib/project";
  import { tauriProjects } from "./lib/projectBackend";
  import { NO_PROJECTS, Projects, type ProjectsState } from "./lib/projects";
  import { forgetCopy, foundCopies, tauriCopies, type FoundCopy } from "./lib/recovery";
  import RenameDialog from "./lib/RenameDialog.svelte";
  import RecoveryDialog from "./lib/RecoveryDialog.svelte";
  import { paneWidth, SPLIT_LIMITS, widestPane, type InformationPart, type PaneName } from "./lib/settings";
  import { settings } from "./lib/settingsState.svelte";
  import SettingsDialog from "./lib/SettingsDialog.svelte";
  import StartScreen from "./lib/StartScreen.svelte";
  import type { Lookup } from "./lib/details";
  import Cards from "./lib/Cards.svelte";
  import { isCardOf } from "./lib/cards";
  import FolderPanel from "./lib/FolderPanel.svelte";
  import DetailsPanel from "./lib/DetailsPanel.svelte";
  import ProfilePage from "./lib/ProfilePage.svelte";
  import ViewPage from "./lib/ViewPage.svelte";
  import { FILE_PANEL, focusIsKept, typesOn } from "./lib/editor/fields";
  import MomentsPanel from "./lib/MomentsPanel.svelte";
  import StylePanel from "./lib/StylePanel.svelte";
  import { indexAt } from "./lib/TabBar.svelte";
  import { NO_TABS, Tabs, type Half as HalfName, type TabState, type TabsState } from "./lib/tabs";
  import { THEME_PREFERENCES, type ThemePreference } from "./lib/theme";
  import { themeState } from "./lib/themeState.svelte";
  import TextLinks from "./lib/TextLinks.svelte";
  import { momentOf } from "./lib/moments";
  import Toolbar from "./lib/Toolbar.svelte";
  import { wordsText } from "./lib/words";

  const labels: Record<ThemePreference, string> = {
    system: "System",
    light: "Light",
    dark: "Dark",
  };

  /** Pictures for the buttons for the layout, as lines on a 16 by 16 grid. */
  const LAYOUT_ICONS: Record<string, string> = {
    explorerPane: "M2 3h12v10H2zM6 3v10",
    informationPane: "M2 3h12v10H2zM10 3v10",
    focusMode: "M2 6V2.5h3.5M10.5 2.5H14V6M14 10v3.5h-3.5M5.5 13.5H2V10",
  };

  const NEWS: Record<News, string> = {
    readAgain: "Read again, as another program changed the file",
    followed: "Another program moved or renamed the file",
    restored: "Restored after a crash, and not saved yet",
  };

  /** The WebAssembly engine version once it has loaded, or the load error. */
  let engine = $state("loading");
  const HALVES = [0, 1] as const;
  /** The pages of the two halves. */
  let views: readonly [EditorView, EditorView] | undefined = $state.raw();
  /** Those that have loaded, until both have. */
  const loaded: EditorView[] = [];
  // Raw, and the style on its own, so that the style panel hears of a change of style
  // and not of every key press: it drops its message then.
  let allStats: readonly [ViewStats, ViewStats] = $state.raw([NO_STATS, NO_STATS]);
  let tabs: Tabs<OpenDocument> | undefined = $state.raw();
  let tabsState: TabsState = $state.raw(NO_TABS);
  /** The page of the half that is used, and what the toolbar and the like show about it. */
  const view = $derived(views?.[tabsState.half]);
  const stats = $derived(allStats[tabsState.half]);
  const style = $derived(stats.style);
  /** Goes up when something in the project's index has changed. */
  let indexed = $state(0);
  const INFORMATION: ReadonlyArray<readonly [InformationPart, string]> = [
    ["details", "Details"],
    ["style", "Style"],
    ["moments", "Moments"],
  ];
  /** As text, so that the same settings are the same value. */
  const paragraphs = $derived(JSON.stringify(stats.selection?.paragraphs ?? []));
  const isSplit = (state: TabsState): boolean => state.halves[1].tabs.length > 0;
  const split = $derived(isSplit(tabsState));
  /** The file that is shown, if there is one. */
  const shownFile = $derived(fileIn(tabsState.active));
  /** The place in the project of the folder whose cards show, if cards do. */
  const cardsOf = $derived(folderPlace(tabsState.active));
  /** The page with its text, unless a view shows in its place. */
  const textView = $derived(tabsState.active?.view === null ? view : undefined);
  let projects: Projects | undefined = $state.raw();
  let projectsState: ProjectsState = $state.raw(NO_PROJECTS);
  /** What was named at start has been opened, or nothing was. */
  let started = $state(false);
  let askDialog: AskDialog;
  let newProjectDialog: NewProjectDialog;
  let moveDialog: MoveDialog;
  let renameDialog: RenameDialog;
  let recoveryDialog: RecoveryDialog;
  let aboutDialog: AboutDialog;
  let settingsDialog: SettingsDialog;
  let undoButton: HTMLButtonElement | undefined = $state();
  let dismissButton: HTMLButtonElement | undefined = $state();
  let linksButton: HTMLButtonElement | undefined = $state();
  let leaveButton: HTMLButtonElement | undefined = $state();
  let textLinks: TextLinks;
  let toolbar: Toolbar;
  let contextMenu: ContextMenu;
  let findBar: FindBar;
  let debugShown = $state(false);
  /** Only the page shows, over the whole screen. */
  let focusMode = $state(false);
  let windowWidth = $state(window.innerWidth);
  let explorerPane: HTMLElement;
  let mainPane: HTMLElement;
  let mainWidth = $state(1);
  /** The half that a dragged tab would go to. */
  let dropping: HalfName | null = $state(null);
  let informationPane: HTMLElement;
  const widthOf = (name: PaneName): number => paneWidth(settings.panes[name].width, windowWidth);
  const columns = $derived.by(() => {
    const width = (name: PaneName): string => (settings.panes[name].shown ? `${widthOf(name)}px` : "0");
    return `${width("explorer")} auto minmax(0, 1fr) auto ${width("information")}`;
  });

  /** What the status bar says about links that another program has left behind. */
  const linksLeft = $derived(leftNotice(projectsState.left, projectsState.project?.items ?? []));

  const commandContext: CommandContext = {
    get view() {
      return textView;
    },
    get viewed() {
      const { active } = tabsState;
      if (!active?.view) return undefined;
      const document = tabs?.documentOf(active.id);
      const focus = (): void => focusView(active.half);
      if (!document) return { hasDocument: false, canUndo: false, canRedo: false, undo: focus, redo: focus, focus };
      void changes;
      const step = (run: () => boolean): void => {
        // A value still being typed is the last change.
        document.commitField();
        // First, or the page of the other half would take the focus if it shows the text.
        enterView(active.half);
        // What was undone in the text shows there.
        if (run()) void tabs?.showTextOf(active.id);
      };
      return {
        hasDocument: true,
        // Asked only when needed: every command for the file looks at `viewed`.
        get canUndo() {
          return document.canUndo;
        },
        get canRedo() {
          return document.canRedo;
        },
        undo: () => step(() => document.undo()),
        redo: () => step(() => document.redo()),
        focus,
      };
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
        canMoveAcross: tabsState.active !== null && t.canMoveAcross(),
        moveAcross: goOn(() => t.moveAcross()),
        showDetails: (across?: boolean) => goOn(() => t.showDetails(undefined, across))(),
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
        openAcross: () => p.openAcross(),
        newFolder: () => p.newFolder(),
        rename: () => p.rename(),
        moveTo: () => {
          const { names, folders, move } = p.moving;
          const run = (folder: string): null => {
            void move(folder);
            return null;
          };
          moveDialog.open({ title: `Move ${names} to…`, button: "Move", folders, run });
        },
        moveUp: () => p.step("up"),
        moveDown: () => p.step("down"),
        archive: () => p.archive(),
        restore: () => p.restore(),
        remove: () => p.remove(),
        sort: () => p.sort(),
        get canShowCards() {
          return p.canShowCards;
        },
        showCards: () => p.showCards(),
        get canEditAbstract() {
          return p.canEditAbstract;
        },
        editAbstract: () => p.editAbstract(),
        canUndo: projectsState.last !== null,
        // The button goes, so its focus must go somewhere. A click leaves the focus alone.
        undo: () => p.undo(document.activeElement !== undoButton),
        dismiss: () => p.dismiss(document.activeElement !== dismissButton),
        hasLinksLeft: projectsState.left.length > 0,
        updateLinks: () => p.catchUp(document.activeElement !== linksButton),
        leaveLinks: () => p.leaveLinks(document.activeElement !== leaveButton),
      };
    },
    get selection() {
      return stats.selection;
    },
    layout: {
      get focusMode() {
        return focusMode;
      },
      toggleFocusMode: () => setFocusMode(!focusMode),
      get findBarShown() {
        return findBar.isShown();
      },
      isPaneShown: (pane) => settings.panes[pane].shown,
      togglePane: (pane) => showPane(pane, !settings.panes[pane].shown),
      goToPane: nextPane,
    },
    linkTo: () => textLinks.linkTo(),
    paste: (plain) => void pasteFromClipboard(plain),
    zoom: (change) => settings.changeZoom(change),
    find: (replace) => void findBar.open(replace),
    findNext: (direction) => void findBar.next(direction),
    get mentionsShown() {
      return settings.mentions.shown;
    },
    toggleMentions: () => settings.changeMentions({ shown: !settings.mentions.shown }),
    get typingAids() {
      return settings.typingAids;
    },
    toggleTypingAids: () => settings.toggleTypingAids(),
    focusToolbar: () => toolbar.focus(),
    toggleDebugPanel: () => (debugShown = !debugShown),
    showAbout: () => aboutDialog.open(),
    showSettings: () => settingsDialog.open(),
  };

  // Views (M4_PLAN section 3.9)

  /** The revision of the document that a view shows in the half that is used, after a change. */
  let changes = $state(0);
  $effect(() => {
    const { active } = tabsState;
    const document = active?.view ? tabs?.documentOf(active.id) : undefined;
    return document?.watch(() => (changes = document.revision));
  });

  const viewIn = (half: HalfName): HTMLElement | null =>
    mainPane.querySelector<HTMLElement>(`[data-half="${half}"] [data-view]`);

  /** Puts the focus in the view of a half. Unless it is new there, a field may keep it. */
  function focusView(half: HalfName, isNew = false): void {
    const shown = viewIn(half);
    const now = document.activeElement;
    if (!isNew && (shown?.contains(now) || focusIsKept() || typesOn(now))) return;
    shown?.focus({ preventScroll: true });
  }

  /** Puts the focus in the view of a half, unless it is where a file is changed already. */
  function enterView(half: HalfName): void {
    if (!document.activeElement?.closest(FILE_PANEL)) viewIn(half)?.focus({ preventScroll: true });
  }

  /** Puts the focus in what the half that is used shows, if anything. */
  function focusShown(): void {
    if (textView) textView.focus();
    else if (tabsState.active) focusView(tabsState.half);
  }

  // Cards (M4_PLAN section 3.10)

  /** What the Information pane is about while cards show: the selected one, or their folder. */
  const cardChosen = $derived.by((): ProjectItem | "several" | null => {
    if (cardsOf === null) return null;
    const items = projectsState.project?.items ?? [];
    const [path, ...more] = [...projectsState.selection.items].filter((p) => isCardOf(cardsOf, p, projectsState.sections));
    return more.length > 0 ? "several" : findItem(items, path ?? cardsOf);
  });
  /** The file on disk whose document is to be open behind the cards. */
  const behind = $derived.by((): string | null => {
    const { project } = projectsState;
    if (!project || !cardChosen || cardChosen === "several" || !canOpen(cardChosen)) return null;
    return fullPath(project.root, cardChosen.path);
  });
  /** Not while the user only passes by with the arrow keys. */
  const ATTACH_MS = 120;
  const cardsTab = $derived(cardsOf === null ? null : (tabsState.active?.id ?? null));
  const attached = $derived(cardsOf === null ? null : (tabsState.active?.file.path ?? null));
  $effect(() => {
    const [id, path] = [cardsTab, behind];
    if (id === null || attached === path) return;
    let timer = setTimeout(async function attach() {
      // What is being typed stays: beside the cards it is about the new one already.
      const isDone = await tabs?.attach(id, path);
      // Another command was running.
      if (isDone === false) timer = setTimeout(attach, ATTACH_MS);
    }, ATTACH_MS);
    return () => clearTimeout(timer);
  });

  /** What the status bar names: of cards the selected one, without waiting until its file is open. */
  const statusPath = $derived.by((): string => {
    if (cardsOf !== null) return cardChosen === null || cardChosen === "several" ? cardsOf : cardChosen.path;
    return shownFile ? (shownPath ?? "Not saved to a file yet") : "No file is open";
  });

  // The layout (M3_PLAN section 3.8)

  /** Changes what shows around the page, or how wide it is. The reader stays where they are. */
  function changeLayout(change: () => void): void {
    const focused = document.activeElement;
    const run = (): void => {
      change();
      flushSync();
    };
    if (views) views[0].keepPlace(() => views?.[1].keepPlace(run));
    else run();
    // What had the focus may have gone, and nothing else has taken it.
    const isGone = (e: Element | null): boolean => e === null || !isDisplayed(e);
    const now = document.activeElement;
    if (isGone(focused) && (now === document.body || isGone(now))) focusShown();
  }

  function showPane(name: PaneName, shown: boolean): void {
    if (settings.panes[name].shown !== shown) changeLayout(() => settings.changePane(name, { shown }));
  }

  function resizePane(name: PaneName, wanted: number, done: boolean): void {
    const width = paneWidth(wanted, windowWidth);
    changeLayout(() => settings.changePane(name, { width }, done));
  }

  function setFocusMode(on: boolean): void {
    if (on === focusMode) return;
    changeLayout(() => (focusMode = on));
    fillScreen(on);
  }

  function fillScreen(on: boolean): void {
    if (isTauri()) getCurrentWindow().setFullscreen(on).catch(console.error);
  }

  /** Shows the tree, where a name is typed. At once, or the field could not take the focus. */
  function showTree(): void {
    const wasFocusMode = focusMode;
    if (!wasFocusMode && settings.panes.explorer.shown) return;
    changeLayout(() => {
      focusMode = false;
      settings.changePane("explorer", { shown: true });
    });
    if (wasFocusMode) fillScreen(false);
  }

  function nextPane(by: 1 | -1): void {
    const halves = HALVES.map((half): Pane => {
      const element = mainPane.querySelector<HTMLElement>(`[data-half="${half}"]`) ?? mainPane;
      return {
        element,
        focus() {
          tabs?.use(half);
          const { active } = tabsState.halves[half];
          if (!active || !views) return focusFirst(element, "button");
          if (active.view) viewIn(half)?.focus();
          else views[half].focus();
          return true;
        },
      };
    });
    const panes: Pane[] = [
      {
        element: explorerPane,
        // The tree has one row for the Tab key once something is selected.
        focus: () => ['[role=treeitem][tabindex="0"]', "[role=treeitem], button"].some((s) => focusFirst(explorerPane, s)),
      },
      ...halves,
      { element: informationPane, focus: () => focusFirst(informationPane, "[role=tab][aria-selected=true]") },
    ];
    goToPane(panes.filter((p) => isDisplayed(p.element)), halves[tabsState.half] ?? halves[0]!, by);
  }

  // The two halves (M3_PLAN section 3.9)

  function setStats(half: HalfName, value: ViewStats): void {
    // A page can tell of itself inside an effect, which must not run again for that.
    const [left, right] = untrack(() => allStats);
    allStats = half === 0 ? [value, right] : [left, value];
  }

  /** The half that a tab goes to when it is dropped at a point of the window, if not its own. */
  function halfFor(id: number, x: number, y: number): HalfName | null {
    const own = tabsState.tabs.find((t) => t.id === id)?.half;
    const under = document.elementFromPoint(x, y);
    if (own === undefined || !under || !mainPane.contains(under) || !tabs?.canMoveAcross(id)) return null;
    if (split) {
      const half = under.closest("[data-half]")?.getAttribute("data-half") === "1" ? 1 : 0;
      return half === own ? null : half;
    }
    // The right half opens there.
    const box = mainPane.getBoundingClientRect();
    return x > box.left + box.width / 2 && !under.closest("[data-tab-row]") ? 1 : null;
  }

  function dropWidth(half: HalfName): number {
    if (!split) return 50;
    return half === 0 ? settings.split : 100 - settings.split;
  }

  const tabBar = {
    labelOf,
    onshow: (id: number) => {
      projects?.dismissMessage();
      void tabs?.show(id);
    },
    onclose: (id: number) => void tabs?.closeTab(id),
    onkeep: (id: number) => tabs?.keep(id),
    onmove: (id: number, index: number) => tabs?.move(id, index),
    canMoveAcross: (id: number) => tabs?.canMoveAcross(id) ?? false,
    onmoveacross: (id: number) => void tabs?.moveAcross(id),
    ondrag(id: number, x: number, y: number) {
      dropping = halfFor(id, x, y);
      return dropping !== null;
    },
    ondragend(id: number, at: { x: number; y: number } | null) {
      dropping = null;
      if (!at || halfFor(id, at.x, at.y) === null) return false;
      const row = document.elementFromPoint(at.x, at.y)?.closest("[data-tab-row]");
      void tabs?.moveAcross(id, row ? indexAt(row, id, at.x) : undefined);
      return true;
    },
    endInput: async () => {
      if (!view?.composing) return;
      await view.finishComposition();
      view.focus();
    },
  };

  /** The style for what a file does not set, or a text without a file: its project's. */
  function defaultsFor(path: string | null): StyleValues {
    return isInProject(path) ? (projectsState.project?.style.settings ?? {}) : {};
  }

  function isInProject(path: string | null): boolean {
    const { project } = projectsState;
    return project !== null && (path === null || placeIn(project.root, path) !== null);
  }

  /** The place of a file in the project, if it is in it. */
  function projectPlace(file: FileState | null): string | null {
    const { project } = projectsState;
    return project && file && file.path !== null ? placeIn(project.root, file.path) : null;
  }
  const shownPlace = $derived(projectPlace(shownFile));
  /** Where the file is: in the project from its folder on, the whole path if it is elsewhere. */
  const shownPath = $derived(shownPlace ?? shownFile?.path ?? null);

  const lookUpLinks = async (path: string, targets: readonly string[]): Promise<Lookup | null> =>
    (await projects?.lookUp(path, targets)) ?? null;

  /** The arrow keys go from one part of the Information pane to the other. */
  function onPartKey(e: KeyboardEvent & { currentTarget: HTMLElement }): void {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const at = INFORMATION.findIndex(([part]) => part === settings.information);
    const by = e.key === "ArrowRight" ? 1 : INFORMATION.length - 1;
    const [next] = INFORMATION[(at + by) % INFORMATION.length] ?? ["details"];
    settings.showInformation(next);
    e.currentTarget.querySelector<HTMLElement>(`#information-${next}`)?.focus();
  }

  function onready(half: HalfName, view: EditorView): void {
    loaded[half] = view;
    const [left, right] = loaded;
    if (left && right) void start([left, right]);
  }

  /** The engine has loaded: open what was named at start, or show the start screen. */
  async function start(ready: readonly [EditorView, EditorView]): Promise<void> {
    const opened = new Tabs<OpenDocument>(
      ready,
      () => new OpenDocument(),
      tauriFiles,
      (question) => askDialog.ask(question),
      (state) => {
        const before = tabsState;
        const uncover = before.picking && !state.picking;
        const switched = HALVES.filter((h) => shows(before.halves[h].active) !== shows(state.halves[h].active));
        // In focus mode the page of the half that is used has all the room.
        const resizes = isSplit(before) !== isSplit(state) || (focusMode && before.half !== state.half);
        if (resizes) changeLayout(() => (tabsState = state));
        else {
          tabsState = state;
          // At once, so that the page can take the focus back.
          if (uncover || switched.length > 0) flushSync();
        }
        // A notice above the page came or went with the other file, and moved the text. A half
        // that did not show until now had no place at all.
        for (const half of switched) ready[half].returnToPlace();
        projects?.tabsChanged(state);
        if (state.tabs.length === 0) setFocusMode(false);
      },
      isTauri()
        ? tauriCopies((path) => {
            const root = projectsState.project?.root ?? null;
            return root === null || path === null || placeIn(root, path) !== null ? root : null;
          })
        : undefined,
      defaultsFor,
      focusView,
      isEntry,
    );
    views = ready;
    tabs = opened;
    projects = new Projects(
      opened,
      tauriProjects,
      (question) => askDialog.ask(question),
      (state) => {
        // Also asked again for a name while the field is still there.
        const isAsking = state.naming !== null && state.naming.asked !== projectsState.naming?.asked;
        const styled = projectsState.project !== state.project;
        projectsState = state;
        if (styled) opened.restyle();
        if (isAsking && state.naming?.at === "tree") showTree();
      },
      (question) => renameDialog.ask(question),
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

  $effect(() => views?.forEach((v) => v.setZoom(settings.zoom / 100)));
  $effect(() => {
    for (const v of views ?? []) v.typingAids = settings.typingAids;
  });

  /** What a half shows, as one value. */
  const shows = (tab: TabState | null): string => (tab ? `${tab.id}:${tab.view ?? ""}:${tab.folder ?? ""}` : "");

  /** Each on its own, so that none hides that a file is not being saved. */
  function messagesOf(half: HalfName) {
    const isUsed = tabsState.half === half;
    const ofFile = tabsState.halves[half].active?.file.message;
    return [
      { from: "project", text: isUsed ? projectsState.message : null, dismiss: () => projects?.dismissMessage() },
      { from: "file", text: (isUsed ? tabsState.message : null) ?? ofFile, dismiss: () => tabs?.dismissMessage() },
    ].filter((m) => m.text);
  }

  /** What a tab is called: a view after its file or folder. */
  function labelOf(tab: TabState): string {
    if (tab.folder !== null) return `${folderName(tab)} · Cards`;
    return tab.view === "details" ? `${nameOf(tab.file)} · Details` : nameOf(tab.file);
  }

  /** The file of a tab: of cards that of the selected one, once it is open. */
  function fileIn(tab: TabState | null): FileState | null {
    return tab && (tab.folder === null || tab.file.path !== null) ? tab.file : null;
  }

  function folderPlace(tab: TabState | null): string | null {
    const { project } = projectsState;
    return project && tab && tab.folder !== null ? placeIn(project.root, tab.folder) : null;
  }

  function folderName(tab: TabState): string {
    const place = folderPlace(tab) ?? "";
    return findItem(projectsState.project?.items ?? [], place)?.name ?? place.replace(/^.*\//, "");
  }

  /** What a file is called: in a project as the Explorer shows it. */
  function nameOf(file: FileState): string {
    return itemOf(file)?.name || file.name;
  }

  /** Whether the file on disk is an entry of the Compendium. */
  function isEntry(path: string): boolean {
    const { project } = projectsState;
    const place = project && placeIn(project.root, path);
    return project !== null && place !== null && findItem(project.items, place)?.entry === true;
  }

  /** Shows the details beside the page, and goes to the first field. */
  async function goToDetails(): Promise<void> {
    if (focusMode) setFocusMode(false);
    settings.showInformation("details");
    showPane("information", true);
    await tick();
    focusFirst(informationPane, "#information-part .part :is(input, select, textarea)");
  }

  /** The file in the tree of the project, if it is there. */
  function itemOf(file: FileState): ProjectItem | null {
    const place = projectPlace(file);
    return place === null ? null : findItem(projectsState.project?.items ?? [], place);
  }

  const title = $derived(
    windowTitle(
      tabsState.active && {
        dirty: shownFile?.dirty ?? false,
        name: tabsState.active.folder === null ? nameOf(tabsState.active.file) : labelOf(tabsState.active),
      },
      projectsState.project?.name,
    ),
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
    // The page that is used now, also if the user goes to the other one meanwhile.
    const page = view;
    const opened = page?.opened;
    try {
      const { html, text } = await readClipboard();
      // Not into a document opened since.
      if (page?.opened === opened) page?.paste({ html: plain ? "" : html, text });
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
    let stopLinks: (() => void) | undefined;
    let stopIndex: (() => void) | undefined;
    themeState.start().then((s) => (stop = s));
    if (isTauri()) {
      invoke<boolean>("debug_panel_wanted")
        .then((wanted) => (debugShown ||= wanted))
        .catch(console.error);
      listen("project-changed", () => void projects?.diskChanged()).then((s) => (stopWatch = s), console.error);
      listen<LinksLeft>("links-left", (e) => projects?.linksLeft(e.payload)).then((s) => (stopLinks = s), console.error);
      listen("index-changed", () => indexed++).then((s) => (stopIndex = s), console.error);
      const win = getCurrentWindow();
      win
        .onCloseRequested(async (e) => {
          // A value being typed for the project is taken even if no file shows.
          view?.commitField();
          if (projects && !(await projects.mayLeave())) {
            e.preventDefault();
            return;
          }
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
      stopLinks?.();
      stopIndex?.();
      projects?.destroy();
      tabs?.destroy();
    };
  });
</script>

<!-- Not every change on disk is told of: on a network drive, or outside a project. -->
<svelte:window
  bind:innerWidth={windowWidth}
  onkeydown={onKeyDown}
  onmouseup={onMouseUp}
  oncontextmenu={onContextMenu}
  onblur={() => void projects?.keep()}
  onfocus={() => projects?.windowFocused()}
/>

{#snippet details(tab: TabState, ids: string)}
  {const shown = $derived(tabs?.documentOf(tab.id))}
  {#if shown && projects}
    <DetailsPanel
      document={shown}
      {ids}
      path={projectPlace(tab.file)}
      called={itemOf(tab.file)?.name ?? null}
      {indexed}
      lookUp={lookUpLinks}
      findEntries={async (query, types) => (await projects?.findEntries(query, types)) ?? []}
      lookAtMentions={async (path) => (await projects?.lookAtMentions(path)) ?? null}
      readCards={async (paths) => (await projects?.readCards(paths)) ?? []}
      onmention={async (entry) => {
        const place = projectPlace(tab.file);
        return place === null ? null : textLinks.showMention(tab.id, place, entry);
      }}
      momentOf={(path, tags) => momentOf(path, tags, projectsState.project?.items ?? [], projectsState.project?.moments ?? [])}
      onopen={(path, across) => void projects?.openAt(path, across)}
      onlinks={(from, to, bond, change) => void projects?.changeLinks(from, to, bond, change)}
      moments={projectsState.project?.moments ?? []}
      onmoment={async (name) => (projects ? projects.changeMoments({ add: name }) : null)}
      onkind={async (name, other) => (await projects?.addRelationship(name, other)) ?? null}
      onnamekind={async (path, kind) => (await projects?.addNameKind(path, kind)) ?? null}
      onrename={async (path, name, names) => (projects ? projects.renameEntry(path, name, names) : false)}
      onnamechange={async (path, before, next) => (projects ? projects.changeNames(path, before, next) : "unasked")}
      onrankchange={async (path, change) => (projects ? projects.changeRank(path, change) : "unasked")}
    />
  {/if}
{/snippet}

<div class={["shell", focusMode && "focused"]} style:grid-template-columns={focusMode ? undefined : columns}>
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
    <div class="layout" role="group" aria-label="Layout">
      {#each LAYOUT_COMMANDS as command (command.name)}
        <button
          type="button"
          aria-label={command.label}
          title={`${command.label} (${command.keys[0]})`}
          aria-pressed={command.coverage && command.coverage(commandContext) === "all"}
          disabled={!isAvailable(command, commandContext)}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => command.run(commandContext)}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d={LAYOUT_ICONS[command.name]} /></svg>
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
    <div class="tools"><Toolbar bind:this={toolbar} context={commandContext} /></div>
    <FindBar bind:this={findBar} {view} found={stats.find} revision={stats.revision} />
  </div>

  <nav
    class={["pane", "explorer", !settings.panes.explorer.shown && "hidden"]}
    aria-label="Project Explorer"
    bind:this={explorerPane}
  >
    <Explorer
      projects={projectsState}
      context={commandContext}
      onselect={(path, how) => projects?.select(path, how)}
      ontoggle={(path) => projects?.toggle(path)}
      oncards={(path) => {
        projects?.goOnIn("tree");
        void projects?.showCardsOf(path);
      }}
      onuse={() => projects?.goOnIn("tree")}
      onopen={(item, stays) => void projects?.openItem(item, stays)}
      onname={(name, away) => void projects?.finishNaming(name, away)}
      oncancelname={(away) => projects?.cancelNaming(away)}
      onmenu={(open) => projects?.holdSelection(open)}
      ondrag={(dragging) => projects?.holdSelection(dragging)}
      ondrop={(to) => void projects?.moveTo(to)}
    />
  </nav>
  {#if settings.panes.explorer.shown && !focusMode}
    <PaneEdge
      label="Width of the Project Explorer"
      area="explorer-edge"
      pane="left"
      width={widthOf("explorer")}
      max={widestPane(windowWidth)}
      onresize={(width, done) => resizePane("explorer", width, done)}
    />
  {/if}

  <main class="main" bind:this={mainPane} bind:clientWidth={mainWidth}>
    {#each HALVES as half (half)}
      {#if half === 1 && split && !focusMode}
        <PaneEdge
          label="Width of the left half"
          pane="left"
          width={Math.round((mainWidth * settings.split) / 100)}
          min={Math.round((mainWidth * SPLIT_LIMITS.min) / 100)}
          max={Math.round((mainWidth * SPLIT_LIMITS.max) / 100)}
          onresize={(width, done) => changeLayout(() => settings.changeSplit((width / mainWidth) * 100, done))}
        />
      {/if}
      <Half
        {half}
        state={tabsState.halves[half]}
        current={tabsState.half === half}
        {split}
        {focusMode}
        share={half === 0 ? settings.split : 100 - settings.split}
        messages={messagesOf(half)}
        bar={tabBar}
        onuse={(half) => tabs?.use(half)}
        onresolve={() => void tabs?.resolve()}
        {onready}
        bind:stats={() => allStats[half], (value) => setStats(half, value)}
      >
        {#if half === 0}
          <div class="debug" data-debug>
            <DebugPanel {view} {stats} file={tabs} fileState={shownFile ?? NO_FILE} shown={debugShown} />
          </div>
        {/if}
        {const shown = $derived(tabsState.halves[half].active)}
        {#if shown?.folder}
          {const folder = $derived(folderPlace(shown) ?? "")}
          {#key shows(shown)}
            <ViewPage id={shows(shown)} label={`Cards of ${folderName(shown)}`} wide>
              <Cards
                projects={projectsState}
                context={commandContext}
                {folder}
                used={tabsState.half === half}
                path={projectPlace(shown.file)}
                document={shown.file.path === null ? undefined : tabs?.documentOf(shown.id)}
                {indexed}
                readCards={async (paths) => (await projects?.readCards(paths)) ?? []}
                onselect={(path, how) => projects?.selectCard(path, how)}
                onopen={(item) => void projects?.openItem(item, true)}
                onfolder={(path) => {
                  projects?.goOnIn("cards");
                  void projects?.showCardsOf(path);
                }}
                onwhole={(whole) => projects?.showWhole(whole)}
                onsection={(path) => projects?.toggleSection(path)}
                onname={(name, away) => void projects?.finishNaming(name, away)}
                oncancelname={(away) => projects?.cancelNaming(away)}
                onabout={async (path, change) => (await projects?.setAbout(path, change)) ?? null}
                onendabstract={(away) => projects?.endAbstract(away)}
                onlost={(path, message) => projects?.lost(path, message)}
                ongiveup={(path) => projects?.giveUp(path)}
                ontypedname={(name) => projects?.typed(name)}
                onhide={(folder, shown, around) => projects?.hideCards(folder, shown, around)}
                onuse={() => projects?.goOnIn("cards")}
                onmenu={(open) => projects?.holdSelection(open)}
                ondrag={(dragging) => projects?.holdSelection(dragging)}
                ondrop={(to) => void projects?.moveTo(to)}
              />
            </ViewPage>
          {/key}
        {:else if shown?.view === "profile"}
          {const shownDocument = $derived(tabs?.documentOf(shown.id))}
          {const place = $derived(projectPlace(shown.file))}
          {#key shown.id}
            <ViewPage id={`${shown.id} profile`} label={`Profile of ${nameOf(shown.file)}`}>
              {#if shownDocument && place !== null}
                <ProfilePage
                  document={shownDocument}
                  path={place}
                  name={nameOf(shown.file)}
                  {indexed}
                  zoom={settings.zoom}
                  moments={projectsState.project?.moments ?? []}
                  lookUp={lookUpLinks}
                  onopen={async (path, across, to) => {
                    if (path !== place) await projects?.openAt(path, across);
                    await textLinks?.showPlace(path, to);
                  }}
                  onedit={() => void goToDetails()}
                  onnotes={() => void tabs?.showTextOf(shown.id)}
                />
              {/if}
            </ViewPage>
          {/key}
        {:else if shown?.view}
          {#key shown.id}
            <ViewPage id={shows(shown)} label={`Details of ${nameOf(shown.file)}`}>
              <div class="view-head">
                <h2>{nameOf(shown.file)}</h2>
                <button type="button" title={DETAILS.keys[0]} onclick={() => void tabs?.showDetails(shown.id)}
                  >{shown.notes ? "Show the notes" : isEntry(shown.file.path ?? "") ? "Show the profile" : "Show the text"}</button
                >
              </div>
              {@render details(shown, `view-${half}`)}
            </ViewPage>
          {/key}
        {/if}
        {#if shown?.notes && !shown.view && !focusMode}
          <div class="notes-head">
            <span>Notes of {nameOf(shown.file)}</span>
            <button type="button" onclick={() => void tabs?.showProfile(shown.id)}>Show the profile</button>
          </div>
        {/if}
        {#if started && half === 0 && !projectsState.project && tabsState.tabs.length === 0}
          <StartScreen
            projects={projectsState}
            context={commandContext}
            onopen={(root) => void projects?.open(root)}
            onforget={(root) => void projects?.forget(root)}
          />
        {:else if started && (half === 0 || split) && !tabsState.halves[half].active}
          <p class="nothing">
            No file is open. {projectsState.project ? "Choose one in the project on the left. " : ""}{#each FILE_COMMANDS.slice(0, 2) as command, i (command.name)}{i > 0 ? " and " : ""}<kbd
                >{command.keys[0]}</kbd
              > {command.name === "newFile" ? "starts a new one" : "opens one"}{/each}.
          </p>
        {/if}
      </Half>
    {/each}
    {#if dropping !== null}
      <div class={["drop", dropping === 0 ? "left" : "right"]} style:width={`${dropWidth(dropping)}%`}></div>
    {/if}
  </main>

  {#if settings.panes.information.shown && !focusMode}
    <PaneEdge
      label="Width of the information pane"
      area="information-edge"
      pane="right"
      width={widthOf("information")}
      max={widestPane(windowWidth)}
      onresize={(width, done) => resizePane("information", width, done)}
    />
  {/if}
  <aside
    class={["pane", "information", !settings.panes.information.shown && "hidden"]}
    aria-label="Information"
    bind:this={informationPane}
  >
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="parts" role="tablist" aria-label="Information" onkeydown={onPartKey}>
      {#each INFORMATION as [part, label] (part)}
        <button
          type="button"
          role="tab"
          id={`information-${part}`}
          aria-selected={settings.information === part}
          aria-controls="information-part"
          tabindex={settings.information === part ? 0 : -1}
          onclick={() => settings.showInformation(part)}>{label}</button
        >
      {/each}
    </div>
    <div id="information-part" role="tabpanel" aria-labelledby={`information-${settings.information}`}>
      {#if settings.information === "style"}
        <StylePanel
          view={textView}
          {style}
          {paragraphs}
          follows={shownFile !== null && isInProject(shownFile.path)}
          project={projectsState.project?.style ?? null}
          onproject={async (changes) => (await projects?.setStyle(changes)) ?? null}
        />
      {:else if settings.information === "moments"}
        {#if projects && projectsState.project}
          {#key projectsState.project.root}
            <MomentsPanel
              project={projectsState.project}
              {indexed}
              look={async () => (await projects?.lookAtMoments()) ?? []}
              onchange={async (change) => (await projects?.changeMoments(change)) ?? null}
              onset={async (path, moment) => (await projects?.setMoment(path, moment)) ?? null}
              onopen={(path, across) => void projects?.openAt(path, across)}
            />
          {/key}
        {:else}
          <p class="muted">Open a project to see its moments.</p>
        {/if}
      {:else if cardsOf !== null}
        {#if cardChosen === "several"}
          <p class="muted">Several cards are selected.</p>
        {:else if cardChosen?.kind === "folder"}
          {#key cardChosen.path}
            <FolderPanel
              folder={cardChosen}
              onabout={async (path, change) => (await projects?.setAbout(path, change)) ?? null}
              onlost={(path, message) => projects?.lost(path, message)}
              ongiveup={(path) => projects?.giveUp(path)}
            />
          {/key}
        {:else if cardChosen && !canOpen(cardChosen)}
          <p class="muted">Lexi cannot open this kind of file yet.</p>
        {:else if tabsState.active && shownPlace !== null && shownPlace === cardChosen?.path}
          {#key shownPlace}{@render details(tabsState.active, "details")}{/key}
        {/if}
      {:else if tabsState.active?.view === "details"}
        <p class="muted">The details of this file show in its tab.</p>
      {:else if tabsState.active}
        <!-- With the mouse, the key for the other half works as it does for files. -->
        <button
          type="button"
          class="in-tab"
          title={`${DETAILS.keys[0]}. With Ctrl, in the other half of the window`}
          disabled={!isAvailable(DETAILS, commandContext)}
          onclick={(e) => {
            if (e.ctrlKey || e.metaKey) void commandContext.file?.showDetails(true);
            else DETAILS.run(commandContext);
          }}>{DETAILS.label}</button
        >
        {#key tabsState.active.id}{@render details(tabsState.active, "details")}{/key}
      {:else}
        <p class="muted">Open a file to see what it says about itself.</p>
      {/if}
    </div>
  </aside>

  <footer class="status-bar">
    <span class="path" title={shownFile?.path}>
      {statusPath}{shownFile?.dirty && (cardsOf === null || shownPath === statusPath) ? " · Unsaved changes" : ""}
    </span>
    <!-- All always there, so that screen readers notice when something comes in. -->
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
        <button
          type="button"
          bind:this={dismissButton}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => DISMISS_OPERATION.run(commandContext)}>{DISMISS_OPERATION.label}</button
        >
      {/if}
    </span>
    <span class="links" role="status">
      {#if projectsState.left.length > 0}
        <span class="what" title={linksLeft}>{linksLeft}</span>
        ·
        <button
          type="button"
          bind:this={linksButton}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => UPDATE_LINKS.run(commandContext)}>{UPDATE_LINKS.label}</button
        >
        <button
          type="button"
          bind:this={leaveButton}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => LEAVE_LINKS.run(commandContext)}>{LEAVE_LINKS.label}</button
        >
      {/if}
    </span>
    {#if stats.words}<span class="words">{wordsText(stats.words)}</span>{/if}
    <button
      type="button"
      class="about settings"
      title={`${SETTINGS.label} (${SETTINGS.keys[0]})`}
      onmousedown={(e) => e.preventDefault()}
      onclick={() => SETTINGS.run(commandContext)}>Settings</button
    >
    <button
      type="button"
      class="about"
      title={ABOUT.label}
      onmousedown={(e) => e.preventDefault()}
      onclick={() => ABOUT.run(commandContext)}>Lexi {engine}</button
    >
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
<RenameDialog bind:this={renameDialog} />
<RecoveryDialog
  bind:this={recoveryDialog}
  ask={(question) => askDialog.ask(question)}
  onrestore={restore}
  onforget={(copy) => forgetCopy(copy.key)}
  onclosed={focusShown}
/>
<AboutDialog bind:this={aboutDialog} version={engine} onclosed={focusShown} />
<SettingsDialog bind:this={settingsDialog} {projects} project={projectsState.project} onclosed={focusShown} />
<TextLinks
  bind:this={textLinks}
  {views}
  stats={allStats}
  tabs={tabsState}
  project={projectsState.project}
  {projects}
  {indexed}
  underlines={settings.mentions.shown && !focusMode ? settings.mentions.choice : null}
  ask={(question) => askDialog.ask(question)}
  askFolder={(asked) => moveDialog.open(asked)}
  onfollow={() => setFocusMode(false)}
  onnotes={async (id) => tabs?.showProfile(id, true)}
  ontext={async (id) => tabs?.showTextOf(id)}
/>
<ContextMenu bind:this={contextMenu} context={commandContext} />
{#if tabsState.picking || projectsState.picking}
  <PickingNotice />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-rows: auto auto 1fr auto;
    grid-template-areas:
      "header header header header header"
      "formatting formatting formatting formatting formatting"
      "explorer explorer-edge main information-edge information"
      "status status status status status";
    height: 100vh;
  }

  .hidden {
    display: none;
  }

  .in-tab,
  .notes-head button,
  .view-head button {
    font: inherit;
    font-size: 0.8rem;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
    cursor: pointer;
  }

  .in-tab {
    margin-bottom: 0.9rem;
  }

  .notes-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    box-sizing: border-box;
    width: 100%;
    max-width: 8.5in;
    margin: 0 auto;
    font-size: 0.85rem;
    color: var(--muted);
  }

  .notes-head button {
    flex: none;
  }

  .view-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1rem;
  }

  .view-head h2 {
    margin: 0;
    font-size: 1.3rem;
    overflow-wrap: anywhere;
  }

  .view-head button {
    flex: none;
  }

  /* Only the page. The find bar still opens above it. */
  .shell.focused {
    grid-template-rows: auto 1fr;
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas: "formatting" "main";
  }

  .focused > :is(.header, .pane, .status-bar),
  .focused .tools {
    display: none;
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

  .file-commands button {
    font: inherit;
    font-size: 0.85rem;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
    cursor: pointer;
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

  .layout {
    display: flex;
    gap: 0.25rem;
    margin-left: auto;
    margin-right: 0.75rem;
  }

  .layout button {
    display: flex;
    padding: 0.25rem 0.35rem;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }

  .layout button[aria-pressed="true"] {
    color: var(--text);
    border-color: var(--border);
    background: var(--paper);
  }

  .layout button:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .layout svg {
    width: 1.1rem;
    height: 1.1rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
  }

  .words {
    flex-shrink: 0;
    font-variant-numeric: tabular-nums;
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

  .explorer {
    grid-area: explorer;
    background: var(--chrome);
  }

  .main {
    grid-area: main;
    position: relative;
    display: flex;
    min-width: 0;
    min-height: 0;
  }

  /* Where a dragged tab would go. */
  .drop {
    position: absolute;
    top: 0;
    bottom: 0;
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    pointer-events: none;
  }

  .drop.left {
    left: 0;
  }

  .drop.right {
    right: 0;
  }

  /* Its parts stand in the column above the page. */
  .debug {
    display: contents;
  }

  .nothing {
    margin: 4rem auto;
    color: var(--muted);
  }

  .information {
    grid-area: information;
    background: var(--chrome);
  }

  .parts {
    display: flex;
    gap: 0.25rem;
    margin-bottom: 0.75rem;
    border-bottom: 1px solid var(--border);
  }

  .parts button {
    font: inherit;
    font-size: 0.9rem;
    padding: 0.25rem 0.6rem;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--muted);
    cursor: pointer;
  }

  .parts button[aria-selected="true"] {
    border-bottom-color: currentColor;
    color: var(--text);
  }

  .muted {
    color: var(--muted);
  }

  .zoom {
    display: flex;
  }

  .last,
  .links {
    display: flex;
    gap: 0.3rem;
    /* The path gives way first. */
    flex-shrink: 0;
    max-width: 50%;
    white-space: nowrap;
  }

  /* The last operation can be there too. */
  .links {
    flex-shrink: 1;
    min-width: 0;
  }

  .last .what,
  .links .what {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .last button,
  .links button {
    padding: 0;
    text-decoration: underline;
  }

  .last button,
  .links button,
  .about,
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
  .links button:hover,
  .about:hover,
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
