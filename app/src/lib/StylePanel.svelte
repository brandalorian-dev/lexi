<script lang="ts">
  // The style (ADR-0012): font, size, first-line indent and spacing. That of the open file,
  // where every change is one undo step and is saved with the file, or that of the project,
  // which its files follow in what they do not set. The selected paragraphs can have a style of
  // their own too, with indents that a file does not have (ADR-0016, ADR-0017).
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { flushSync, onMount } from "svelte";
  import type { EditorView } from "./editor/view";
  import { styleFrom, type ParagraphSetting, type ParagraphState, type StyleData, type StyleSetting } from "./engine";
  import type { ProjectStyle, StyleChanges } from "./project";
  import { inUnit, lengthIn, type LengthUnit } from "./settings";
  import { settings } from "./settingsState.svelte";

  interface Props {
    view: EditorView | undefined;
    style: StyleData | null;
    /** The selected paragraphs (`ParagraphState[]`) as JSON: a new value only when they differ. */
    paragraphs: string;
    /** The file follows the project's style. */
    follows: boolean;
    /** The style of the open project. */
    project: ProjectStyle | null;
    /** Changes it, and returns why that was not possible, if so. */
    onproject: (changes: StyleChanges) => Promise<string | null>;
  }

  let { view, style: fileStyle, paragraphs: paragraphsJson, follows, project, onproject }: Props = $props();

  type Setting = StyleSetting | ParagraphSetting;

  let chosen = $state<"paragraphs" | "file" | "project">("file");
  const scope = $derived(chosen === "project" && !project ? "file" : chosen);
  const isProject = $derived(scope === "project");
  const paragraphs = $derived(JSON.parse(paragraphsJson) as ParagraphState[]);
  const projectStyle = $derived.by((): StyleData | null => {
    if (!project) return null;
    const { settings, unusable, problem } = project;
    const isDefault = Object.keys(settings).length === 0 && unusable.length === 0;
    return { ...styleFrom(settings), isDefault, unusable: [...unusable], problem };
  });
  /** What the fields show. */
  const style = $derived(isProject ? projectStyle : fileStyle);

  /** The font that comes with Lexi and stands in for a missing one. */
  const FALLBACK = "Gelasio";
  const NAMES: Record<StyleSetting, string> = {
    font: "font",
    size: "size",
    indent: "first-line indent",
    "line-spacing": "line spacing",
    "paragraph-spacing": "space after paragraphs",
  };

  /** The font families on this computer, once they are known. */
  let installed: string[] | undefined = $state();
  let message = $state("");

  onMount(() => {
    if (!isTauri()) return;
    invoke<string[]>("list_fonts")
      .then((names) => (installed = names))
      .catch((error: unknown) => console.error("lexi: the fonts could not be listed", error));
  });

  const same = (a: string, b: string): boolean => a.toLowerCase() === b.toLowerCase();
  /** The fonts in use: of the file or project, or of each of the selected paragraphs. */
  const used = $derived.by(() => {
    if (!style) return [];
    if (scope !== "paragraphs") return [style.font];
    return paragraphs.map(({ settings: own }) => own.font ?? style.font);
  });
  const fonts = $derived.by(() => {
    const names = [...(installed ?? []), FALLBACK];
    for (const name of style ? [style.font, ...used] : []) if (!names.some((n) => same(n, name))) names.push(name);
    return [...new Set(names)].sort((a, b) => a.localeCompare(b));
  });
  /** The font as the list spells it, or null where the selected paragraphs differ. */
  const font = $derived.by(() => {
    const [first = style?.font ?? "", ...others] = used;
    return others.every((n) => same(n, first)) ? (fonts.find((n) => same(n, first)) ?? "") : null;
  });
  const missing = $derived(
    installed === undefined
      ? []
      : used.filter((name, i) => used.indexOf(name) === i && ![...(installed ?? []), FALLBACK].some((n) => same(n, name))),
  );
  const locked = $derived(
    (!isProject && !view) || !style || (scope === "paragraphs" ? paragraphs.length === 0 : style.problem !== null),
  );
  const unusable = $derived(scope === "paragraphs" || !style ? [] : style.unusable);
  /** Nothing to put back. */
  const isUnset = $derived(
    scope === "paragraphs"
      ? paragraphs.every(({ settings }) => Object.keys(settings).length === 0)
      : (style?.isDefault ?? true),
  );
  const indent = $derived(
    style && (style.indent.unit === settings.unit ? style.indent.value : inUnit(style.indent.points, settings.unit)),
  );
  /** Inches in the unit that is shown. */
  const inches = (n: number): number => inUnit(n * 72, settings.unit);
  const rounded = (n: number | undefined): number | undefined => n && Math.round(n * 100) / 100;

  // Another document, a change or an undo: an old message no longer applies.
  $effect(() => {
    void style;
    void paragraphsJson;
    void scope;
    message = "";
  });

  async function change(field: HTMLInputElement | HTMLSelectElement, setting: Setting, unit = ""): Promise<void> {
    delete field.dataset.typing;
    const isFor = scope;
    const value = field.value.trim();
    let error: string | null = "";
    if (value !== "" && isFor === "project") error = await onproject({ [setting]: value + unit });
    else if (isFor !== "project") {
      if (!view) return;
      // Waits only if it must: DocumentFile counts on the value being set at once.
      if (view.composing) await view.finishComposition();
      message = "";
      if (value !== "") {
        error =
          isFor === "paragraphs"
            ? view.setParagraphs(setting as ParagraphSetting, value + unit)
            : view.setStyle(setting as StyleSetting, value + unit);
      }
      // The page of the other half may come next in the same moment. Without this step between
      // them the field would not notice, and go on showing what was typed.
      flushSync();
    }
    // The other style may show by now, which has its own values.
    if (error === null || isFor !== scope) return;
    // Not taken: show what there is.
    field.value = String(shown(setting) ?? "");
    message = error;
  }

  /** What the selected paragraphs have, or null where they differ. */
  function shownInParagraphs(setting: Exclude<ParagraphSetting, "font">): number | null {
    const values = paragraphs.map(({ settings: own, startsFlush }): number => {
      const text = own[setting];
      switch (setting) {
        case "size":
          return text ? lengthIn(text, "pt") : (rounded(style?.size) ?? 0);
        case "line-spacing":
          return text ? Number(text) : (style?.lineSpacing ?? 0);
        case "paragraph-spacing":
          return text ? lengthIn(text, "pt") : (rounded(style?.paragraphSpacing) ?? 0);
        case "indent":
          return text ? lengthIn(text, settings.unit) : startsFlush ? 0 : (indent ?? 0);
        default:
          return text ? lengthIn(text, settings.unit) : 0;
      }
    });
    const [first = null] = values;
    return values.every((value) => value === first) ? first : null;
  }

  function shown(setting: Setting): string | number | null | undefined {
    if (setting === "font") return font;
    if (scope === "paragraphs") return shownInParagraphs(setting);
    switch (setting) {
      case "size":
        return rounded(style?.size);
      case "indent":
        return indent;
      case "line-spacing":
        return style?.lineSpacing;
      case "paragraph-spacing":
        return rounded(style?.paragraphSpacing);
    }
  }

  async function reset(): Promise<void> {
    if (isProject) {
      const names = Object.keys(NAMES) as StyleSetting[];
      message = (await onproject(Object.fromEntries(names.map((name) => [name, null])))) ?? "";
      view?.focus();
      return;
    }
    if (!view) return;
    if (view.composing) await view.finishComposition();
    const error = scope === "paragraphs" ? view.resetParagraphs() : view.resetStyle();
    message = error ?? "";
    // The button is off now, and would keep the keys.
    view.focus();
  }

  /** A key is being handled in the closed font list, which changes it at once. */
  let listKey = false;

  function onListKey(): void {
    listKey = true;
    setTimeout(() => (listKey = false), 0);
  }

  async function chooseFont(list: HTMLSelectElement): Promise<void> {
    const byKey = listKey;
    await change(list, "font");
    // Chosen from the open list: the next key is for the text, not another font.
    if (!byKey) view?.focus();
  }
</script>

{#snippet choice(value: typeof chosen, label: string)}
  <label><input type="radio" name="style-of" checked={scope === value} onchange={() => (chosen = value)} /> {label}</label>
{/snippet}

{#snippet number(setting: Setting, label: string, unit: string, min: number, max: number, step: number)}
  <label for={`style-${setting}`}>{label}</label>
  <span class="field">
    <input
      id={`style-${setting}`}
      type="number"
      {min}
      {max}
      {step}
      value={shown(setting)}
      placeholder={locked || shown(setting) !== null ? undefined : "Mixed"}
      disabled={locked}
      oninput={(e) => (e.currentTarget.dataset.typing = "")}
      onblur={(e) => delete e.currentTarget.dataset.typing}
      onchange={(e) => change(e.currentTarget, setting, unit)}
    />
    {#if setting === "indent"}
      <select
        aria-label="Unit of length"
        value={settings.unit}
        onchange={(e) => settings.chooseUnit(e.currentTarget.value as LengthUnit)}
      >
        <option value="in">in</option>
        <option value="cm">cm</option>
      </select>
    {:else if unit}
      <span class="unit">{unit}</span>
    {/if}
  </span>
{/snippet}

<section class="style" aria-label="Style" data-style-panel>
  <h3>Style</h3>
  <div class="scope" role="radiogroup" aria-label="Style of">
    {@render choice("paragraphs", "Selected paragraphs")}
    {@render choice("file", "This file")}
    {#if project}{@render choice("project", "Whole project")}{/if}
  </div>
  <!-- The project's style is not undone with the text, so there the fields keep Ctrl+Z. -->
  <div class="settings" data-typing={isProject ? "" : undefined}>
    <label for="style-font">Font</label>
    <select
      id="style-font"
      value={font ?? ""}
      disabled={locked}
      onkeydown={onListKey}
      onkeypress={onListKey}
      onchange={(e) => chooseFont(e.currentTarget)}
    >
      {#if font === null}<option value="" disabled hidden>Mixed</option>{/if}
      {#each fonts as name (name)}
        <option value={name}>{name}</option>
      {/each}
    </select>
    {@render number("size", "Size", "pt", 6, 72, 1)}
    <!-- The arrow keys count from the lowest value, so that is a whole number: 0 is reached. A lower one can be typed. -->
    {@render number("indent", "First-line indent", settings.unit, scope === "paragraphs" ? -Math.floor(inches(2)) : 0, inches(2), 0.1)}
    {#if scope === "paragraphs"}
      {@render number("left-indent", "Indent from left", settings.unit, 0, inches(4), 0.1)}
      {@render number("right-indent", "Indent from right", settings.unit, 0, inches(4), 0.1)}
    {/if}
    {@render number("line-spacing", "Line spacing", "", 1, 3, 0.05)}
    {@render number("paragraph-spacing", scope === "paragraphs" ? "Space after" : "Space after paragraphs", "pt", 0, 72, 1)}
  </div>
  <button type="button" disabled={locked || isUnset} onclick={reset}>
    {scope === "paragraphs" ? "Use the file's style" : follows && !isProject ? "Use the project's style" : "Use the defaults"}
  </button>

  <div class="messages" role="status">
    {#if scope === "paragraphs"}
      {#if view && paragraphs.length === 0}
        <p>Put the caret in a paragraph or a quote. Headings follow the style of the file.</p>
      {/if}
    {:else if style?.problem}
      <p>
        The style cannot be read or changed, because {isProject ? "lexi.yaml in the project's folder" : "the header at the top of this file"}
        {style.problem === "invalid" ? "is not valid YAML" : "is not a plain list of entries"}.
        {isProject ? "The files can still be edited." : "The text can still be edited, and the header stays as it is."}
      </p>
    {/if}
    {#each missing as name (name)}
      <p>{name} is not installed here, so {FALLBACK} is shown in its place. The {isProject ? "project" : "file"} keeps {name}.</p>
    {/each}
    {#each unusable as setting (setting)}
      <p>
        Lexi cannot use the {NAMES[setting]} in {isProject ? "the project's lexi.yaml" : "this file"}, so the default is
        shown. Changing it here replaces it.
      </p>
    {/each}
    {#if message}<p class="error">{message}</p>{/if}
  </div>
</section>

<style>
  /* A drawing layer of its own. Without it WebKitGTK draws these controls again on every
     key press in the text, which took 8 ms of each frame in WSLg. */
  .style {
    will-change: transform;
  }

  h3 {
    font-size: 0.95rem;
    margin: 0 0 0.5rem;
  }

  .scope {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.9rem;
    margin-bottom: 0.6rem;
    font-size: 0.9rem;
  }

  .scope label {
    display: flex;
    align-items: center;
    gap: 0.3rem;
  }

  .scope input {
    flex: none;
    margin: 0;
  }

  .settings {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 0.4rem 0.5rem;
    margin-bottom: 0.6rem;
  }

  .field {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    width: 8.5rem;
  }

  .unit {
    color: var(--muted);
    width: 2.4rem;
  }

  input,
  select,
  button {
    font: inherit;
    font-size: 0.85rem;
    box-sizing: border-box;
    padding: 0.2rem 0.4rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
  }

  input {
    flex: 1;
    min-width: 0;
  }

  #style-font {
    width: 8.5rem;
  }

  button {
    cursor: pointer;
  }

  :disabled {
    opacity: 0.5;
    cursor: default;
  }

  .messages p {
    margin: 0.6rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
  }

  .messages .error {
    color: #b3261e;
  }

  :global([data-theme="dark"]) .messages .error {
    color: #f2b8b5;
  }
</style>
