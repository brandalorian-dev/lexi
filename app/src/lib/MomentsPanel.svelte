<script lang="ts">
  // The moments of the project in the Information pane (M4_PLAN section 3.6): their order, and
  // what takes place at each.
  import { tick } from "svelte";
  import { GROUP_NAMES, isInputMethodKey, isRepeated, isShowable, takeNow, type FoundEntry, type ProjectFile } from "./details";
  import "./details.css";
  import EntryField from "./EntryField.svelte";
  import MomentPick from "./MomentPick.svelte";
  import { EARLIER, findScenes, foldersAt, sameMoment, usedText, type MomentChange, type MomentUse } from "./moments";
  import type { ProjectData } from "./project";

  interface Props {
    project: ProjectData;
    /** Goes up when something in the index has changed. */
    indexed: number;
    look: () => Promise<MomentUse[]>;
    /** Changes the list. Returns why it could not, or false if the user cancelled. */
    onchange: (change: MomentChange) => Promise<string | false | null>;
    /** Lets a file or folder take place at a moment, or at none, and returns the same. */
    onset: (path: string, moment: string | null) => Promise<string | false | null>;
    onopen: (path: string, across: boolean) => void;
  }

  let { project, indexed, look, onchange, onset, onopen }: Props = $props();

  let uses: readonly MomentUse[] = $state.raw([]);
  let message = $state("");
  let unfolded: ReadonlySet<string> = $state.raw(new Set<string>());
  /** The one that goes once another has taken its place. */
  let removing: string | null = $state(null);
  let newField: HTMLInputElement | undefined = $state();
  let asked = 0;

  $effect(() => {
    void indexed;
    void project;
    const turn = ++asked;
    look()
      .then((found) => {
        if (turn === asked) uses = found;
      })
      .catch((error: unknown) => console.error("lexi: the moments could not be looked at", error));
  });

  const NOTHING: Omit<MomentUse, "name" | "listed"> = { files: [], profiles: [], period: null };
  /** The list itself comes from the project, so that it is never behind. */
  function rowOf(name: string) {
    const use = uses.find((u) => sameMoment(u.name, name)) ?? NOTHING;
    return { ...NOTHING, ...use, name, folders: foldersAt(project.items, name) };
  }
  const rows = $derived(project.moments.map(rowOf));
  /** It is not in the list, and shows if something has it. */
  const earlier = $derived(rowOf(EARLIER));
  const unlisted = $derived(uses.filter((u) => ![EARLIER, ...project.moments].some((m) => sameMoment(m, u.name))));
  type Row = (typeof rows)[number];
  const isUsed = ({ folders, files, profiles }: Row): boolean => folders.length + files.length + profiles.length > 0;

  async function run(change: MomentChange): Promise<boolean> {
    const error = await onchange(change);
    message = error || "";
    return error === null;
  }

  async function set(path: string, moment: string | null): Promise<void> {
    message = (await onset(path, moment)) || "";
  }

  async function add(field: HTMLInputElement): Promise<void> {
    const name = field.value.trim();
    if (name === "") return;
    // At once: the user may go on typing the next one.
    field.value = "";
    if (!(await run({ add: name })) && field.value === "") field.value = name;
  }

  async function rename(field: HTMLInputElement, from: string): Promise<void> {
    const to = field.value.trim();
    const isDone = to !== "" && to !== from && (await run({ rename: [from, to] }));
    if (isDone && unfolded.has(from)) unfolded = new Set([...unfolded, to]);
    if (!isDone && field.isConnected) field.value = from;
  }

  async function move(e: MouseEvent & { currentTarget: HTMLButtonElement }, name: string, to: number): Promise<void> {
    const { label = "" } = e.currentTarget.dataset;
    if (!(await run({ move: [name, to] }))) return;
    await tick();
    // The row is another one. At the end of the list, its other button goes on.
    const row = document.getElementById(`moment-${to}`)?.closest("li");
    const buttons = Array.from(row?.querySelectorAll<HTMLButtonElement>("button[data-label]:not(:disabled)") ?? []);
    (buttons.find((b) => b.dataset.label === label) ?? buttons[0])?.focus();
  }

  async function remove(row: Row): Promise<void> {
    if (isUsed(row)) {
      removing = removing === row.name ? null : row.name;
      return;
    }
    if (await run({ remove: [row.name, null] })) newField?.focus();
  }

  async function replace(name: string, instead: string | null): Promise<void> {
    if (instead === null) return;
    removing = null;
    if (await run({ remove: [name, instead] })) newField?.focus();
  }

  function fold(name: string): void {
    const next = new Set(unfolded);
    if (!next.delete(name)) next.add(name);
    unfolded = next;
  }

  const find = async (query: string): Promise<FoundEntry[]> =>
    findScenes(project.items, project.compendium, query).map(({ path, name }) => ({
      file: { path, name, group: path.startsWith("Research/") ? "research" : "publications", entry: null },
      by: null,
      target: null,
    }));
  /** The folder it is in: many scenes can be called alike. */
  const placeOf = ({ file }: FoundEntry): string => {
    const [, ...folders] = file.path.split("/").slice(0, -1);
    return folders.length > 0 ? ` · ${folders.join(" / ")}` : "";
  };

  /** `was` is what Escape brings back. */
  function onKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }, was: string): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== "Escape")) return;
    e.preventDefault();
    if (e.key === "Escape") e.currentTarget.value = was;
    else takeNow(e.currentTarget);
  }
</script>

{#snippet name(file: ProjectFile)}
  {#if isShowable(file)}
    <button
      type="button"
      class="name"
      title={`Open ${file.path}. With Ctrl, in the other half of the window`}
      onclick={(e) => onopen(file.path, e.ctrlKey || e.metaKey)}>{file.name}</button
    >
  {:else}
    <span class="name" title={file.path}>{file.name}</span>
  {/if}
{/snippet}

{#snippet drop(what: string, path: string, moment: string)}
  <button type="button" class="drop" aria-label={`Take ${what} out of ${moment}`} title="Take it out" onclick={() => void set(path, null)}>×</button>
{/snippet}

{#snippet scenes(row: Row)}
  <ul aria-label={`What takes place at ${row.name}`}>
    {#each row.folders as folder (folder.path)}
      <li class="line">
        <span class="name" title={folder.path}>{folder.name}</span><span class="note">folder</span>
        {@render drop(folder.name, folder.path, row.name)}
      </li>
    {/each}
    {#each row.files as file (file.path)}
      <li class="line">{@render name(file)}{@render drop(file.name, file.path, row.name)}</li>
    {/each}
  </ul>
{/snippet}

{#snippet profiles(row: Row)}
  {#if row.profiles.length > 0}
    <h4>History in</h4>
    <ul aria-label={`History until ${row.name}`}>
      {#each row.profiles as file (file.path)}
        <li class="line">{@render name(file)}<span class="note">{GROUP_NAMES[file.group]}</span></li>
      {/each}
    </ul>
  {/if}
{/snippet}

<section
  class="details"
  aria-label="Moments"
  data-types-on
  onchangecapture={(e) => {
    if (isRepeated(e)) e.stopPropagation();
  }}
>
  <div role="status">{#if message}<p class="error">{message}</p>{/if}</div>
  <p class="none">The points in the story that the history of an entry goes by, in the order of the story.</p>
  <ul class="moments" aria-label="Moments">
    {#each rows as row, at (row.name)}
      <li>
        <div class="line">
          <input
            id={`moment-${at}`}
            type="text"
            aria-label={`Name of the moment ${row.name}`}
            autocomplete="off"
            value={row.name}
            onkeydown={(e) => onKey(e, row.name)}
            onchange={(e) => void rename(e.currentTarget, row.name)}
          />
          <button type="button" class="drop" data-label="up" aria-label={`Move ${row.name} up`} title="Move up" disabled={at === 0} onclick={(e) => void move(e, row.name, at - 1)}>↑</button>
          <button type="button" class="drop" data-label="down" aria-label={`Move ${row.name} down`} title="Move down" disabled={at === rows.length - 1} onclick={(e) => void move(e, row.name, at + 1)}>↓</button>
          <button type="button" class="drop" aria-label={`Remove the moment ${row.name}`} title="Remove" onclick={() => void remove(row)}>×</button>
        </div>
        {#if removing === row.name}
          <div class="line instead">
            <span class="note">Put in its place</span>
            <MomentPick
              label={`What takes the place of ${row.name}`}
              value={null}
              moments={project.moments}
              taken={(m) => sameMoment(m, row.name)}
              onpick={(instead) => void replace(row.name, instead)}
              onmoment={(added) => run({ add: added })}
            />
            <button type="button" class="drop" aria-label={`Keep ${row.name}`} title="Keep it" onclick={() => (removing = null)}>×</button>
          </div>
        {/if}
        <button type="button" class="more" aria-expanded={unfolded.has(row.name)} aria-label={`${row.name}: ${usedText(row.folders.length, row)}`} onclick={() => fold(row.name)}>
          {unfolded.has(row.name) ? "▾" : "▸"} {usedText(row.folders.length, row)}
        </button>
        {#if unfolded.has(row.name)}
          <div class="uses">
            {@render scenes(row)}
            <EntryField
              id={`moment-${at}-found`}
              label={`Folder or scene that takes place at ${row.name}`}
              hint="Add a folder or scene"
              disabled={false}
              path={null}
              {find}
              note={placeOf}
              onpick={(entry) => void set(entry.file.path, row.name)}
            />
            {@render profiles(row)}
            {#if row.period}
              <h4>Period</h4>
              <div class="line">{@render name(row.period)}</div>
            {/if}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  <input
    id="moments-new"
    type="text"
    aria-label="Add a moment"
    placeholder="Add a moment, such as Book 1"
    autocomplete="off"
    bind:this={newField}
    onkeydown={(e) => onKey(e, "")}
    onchange={(e) => void add(e.currentTarget)}
  />
  {#if isUsed(earlier)}
    <div class="part apart" role="group" aria-label={EARLIER}>
      <h4>{EARLIER}</h4>
      <p class="none">Before all others in the list.</p>
      {@render scenes(earlier)}
      {@render profiles(earlier)}
    </div>
  {/if}
  {#each unlisted as { name: moment, profiles } (moment)}
    <div class="part apart" role="group" aria-label={moment}>
      <h4>{moment}</h4>
      <p class="none">Not in the list, so it does not count yet. These have history until then:</p>
      <ul>{#each profiles as file (file.path)}<li class="line">{@render name(file)}</li>{/each}</ul>
      <button type="button" class="button" onclick={() => void run({ add: moment })}>Add to the list</button>
    </div>
  {/each}
</section>

<style>
  .details {
    will-change: transform;
  }

  .moments {
    margin: 0.6rem 0;
  }

  .moments > li {
    margin-bottom: 0.6rem;
  }

  .line {
    margin-bottom: 0.15rem;
  }

  .instead .note {
    flex: none;
  }

  .uses {
    margin: 0.3rem 0 0 0.75rem;
  }

  .apart {
    margin-top: 0.9rem;
  }

  .error {
    margin: 0 0 0.6rem;
    font-size: 0.85rem;
    color: #b3261e;
  }

  :global([data-theme="dark"]) .error {
    color: #f2b8b5;
  }
</style>
