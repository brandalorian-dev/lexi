<script lang="ts">
  // Lexi's settings, and what the open project calls its Compendium (owner's decision of
  // 2026-12-29: for that project only, and its folder is renamed too).
  import type { CompendiumChange, ProjectData } from "./project";
  import type { Projects } from "./projects";
  import { settings } from "./settingsState.svelte";
  import { MENTION_CHOICES, type LengthUnit, type MentionChoice } from "./settings";
  import { THEME_PREFERENCES, type ThemePreference } from "./theme";
  import { themeState } from "./themeState.svelte";

  interface Props {
    projects: Projects | undefined;
    project: ProjectData | null;
    onclosed: () => void;
  }

  let { projects, project, onclosed }: Props = $props();

  const NAMES: readonly string[] = ["Compendium", "World-Building", "Lore", "Codex", "Index"];
  const THEMES: Readonly<Record<ThemePreference, string>> = { system: "As the system", light: "Light", dark: "Dark" };
  const UNITS: ReadonlyArray<readonly [LengthUnit, string]> = [
    ["in", "Inches"],
    ["cm", "Centimeters"],
  ];

  const MENTIONS: Readonly<Record<MentionChoice, string>> = {
    all: "Every time",
    paragraph: "Its first time in a paragraph",
    file: "Its first time in a file",
  };

  let dialog: HTMLDialogElement;
  /** One of the names, or "" for another one. */
  let chosen = $state("Compendium");
  let own = $state("");
  let error = $state("");
  let renaming = $state(false);
  const name = $derived((chosen || own).trim());
  /** What the name means for the project, once that is known. */
  let change: (CompendiumChange & { name: string }) | null = $state.raw(null);
  const isNew = $derived(project !== null && name !== "" && name !== project.compendium);

  export function open(): void {
    if (dialog.open) return;
    reset();
    dialog.showModal();
  }

  function reset(): void {
    const now = project?.compendium ?? "Compendium";
    chosen = NAMES.includes(now) ? now : "";
    own = chosen === "" ? now : "";
    error = "";
  }

  $effect(() => {
    const wanted = name;
    change = null;
    if (!isNew || !projects) return;
    let isOver = false;
    projects
      .lookAtCompendiumName(wanted)
      .then((found) => {
        if (!isOver) change = found && { ...found, name: wanted };
      })
      .catch((e: unknown) => console.error("lexi: the name could not be looked at", e));
    return () => (isOver = true);
  });

  async function rename(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!projects || renaming || !change?.possible) return;
    renaming = true;
    error = (await projects.renameCompendium(name)) ?? "";
    renaming = false;
    if (error === "") reset();
  }
</script>

<dialog bind:this={dialog} onclose={onclosed} aria-labelledby="settings-title">
  <h2 id="settings-title">Settings</h2>
  {#if project}
    <h3>This project: {project.name}</h3>
    <form onsubmit={rename}>
      <label for="settings-compendium">Name of the Compendium</label>
      <span class="choice">
        <select id="settings-compendium" bind:value={chosen} onchange={() => (error = "")}>
          {#each NAMES as name (name)}<option value={name}>{name}</option>{/each}
          <option value="">Another name</option>
        </select>
        {#if chosen === ""}
          <input
            type="text"
            aria-label="Another name for the Compendium"
            spellcheck="false"
            autocomplete="off"
            bind:value={own}
            oninput={() => (error = "")}
          />
        {/if}
        <button type="submit" disabled={!isNew || !change?.possible || renaming}>Rename</button>
      </span>
      <p class="hint" role="status">
        {#if !isNew}
          The folder with your characters, settings and other entries.
        {:else if change && !change.possible}
          A folder in a project cannot have this name.
        {:else if change}
          The folder “{project.compendium}” will be called “{name}” on the disk too{change.links === 0
            ? ""
            : `, and ${change.links === 1 ? "1 link that names" : `${change.links} links that name`} it will follow`}. You can undo
          this in the status bar.
        {/if}
      </p>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </form>
  {/if}
  <h3>Lexi</h3>
  <div class="grid">
    <label for="settings-theme">Theme</label>
    <select
      id="settings-theme"
      value={themeState.preference}
      onchange={(e) => void themeState.choose(e.currentTarget.value as ThemePreference)}
    >
      {#each THEME_PREFERENCES as preference (preference)}<option value={preference}>{THEMES[preference]}</option>{/each}
    </select>
    <label for="settings-unit">Lengths in</label>
    <select id="settings-unit" value={settings.unit} onchange={(e) => settings.chooseUnit(e.currentTarget.value as LengthUnit)}>
      {#each UNITS as [unit, label] (unit)}<option value={unit}>{label}</option>{/each}
    </select>
    <label for="settings-aids">Smart punctuation</label>
    <input id="settings-aids" type="checkbox" checked={settings.typingAids} onchange={() => settings.toggleTypingAids()} />
    <label for="settings-mentions">Underline names and keywords</label>
    <input
      id="settings-mentions"
      type="checkbox"
      checked={settings.mentions.shown}
      onchange={(e) => settings.changeMentions({ shown: e.currentTarget.checked })}
    />
    <label for="settings-mention-choice">Underline an entry</label>
    <select
      id="settings-mention-choice"
      disabled={!settings.mentions.shown}
      value={settings.mentions.choice}
      onchange={(e) => settings.changeMentions({ choice: e.currentTarget.value as MentionChoice })}
    >
      {#each MENTION_CHOICES as choice (choice)}<option value={choice}>{MENTIONS[choice]}</option>{/each}
    </select>
  </div>
  <div class="choices">
    <!-- svelte-ignore a11y_autofocus (in a dialog this is where the focus goes) -->
    <button type="button" autofocus onclick={() => dialog.close()}>Close</button>
  </div>
</dialog>

<style>
  dialog {
    width: 32rem;
    max-width: 90vw;
    padding: 1rem 1.25rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 24px var(--shadow);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }

  h2 {
    margin: 0;
    font-size: 1rem;
  }

  h3 {
    margin: 1rem 0 0.5rem;
    font-size: 0.9rem;
    overflow-wrap: anywhere;
  }

  form label {
    display: block;
    margin-bottom: 0.2rem;
  }

  .choice {
    display: flex;
    gap: 0.5rem;
  }

  .choice select,
  .choice input {
    flex: 1;
    min-width: 0;
  }

  .grid {
    display: grid;
    grid-template-columns: max-content minmax(0, 14rem);
    align-items: center;
    gap: 0.5rem 1rem;
  }

  .grid input {
    justify-self: start;
  }

  select,
  input,
  button {
    font: inherit;
    padding: 0.3rem 0.5rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
  }

  button {
    padding: 0.3rem 0.8rem;
    background: var(--chrome);
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .hint {
    min-height: 2.4em;
    margin: 0.4rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .error {
    margin: 0.4rem 0 0;
    color: #d1242f;
    overflow-wrap: anywhere;
  }

  .choices {
    display: flex;
    justify-content: flex-end;
    margin-top: 1rem;
  }

  :is(button, input, select):focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
