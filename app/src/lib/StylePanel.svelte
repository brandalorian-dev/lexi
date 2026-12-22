<script lang="ts">
  // The style of the open file (ADR-0012): font, size, first-line indent and spacing.
  // Every change is one undo step and is saved with the file.
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { EditorView } from "./editor/view";
  import type { StyleData, StyleSetting } from "./engine";
  import { inUnit, type LengthUnit } from "./settings";
  import { settings } from "./settingsState.svelte";

  interface Props {
    view: EditorView | undefined;
    style: StyleData | null;
  }

  let { view, style }: Props = $props();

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
  const fonts = $derived.by(() => {
    const names = [...(installed ?? []), FALLBACK];
    if (style && !names.some((n) => same(n, style.font))) names.push(style.font);
    return [...new Set(names)].sort((a, b) => a.localeCompare(b));
  });
  /** The file's font as the list spells it. */
  const font = $derived(fonts.find((n) => same(n, style?.font ?? "")) ?? "");
  const missing = $derived(
    installed !== undefined && style !== null && ![...installed, FALLBACK].some((n) => same(n, style.font)),
  );
  const locked = $derived(!view || !style || style.problem !== null);
  const indent = $derived(
    style && (style.indent.unit === settings.unit ? style.indent.value : inUnit(style.indent.points, settings.unit)),
  );
  const rounded = (n: number | undefined): number | undefined => n && Math.round(n * 100) / 100;

  // Another document, a change or an undo: an old message no longer applies.
  $effect(() => {
    void style;
    message = "";
  });

  async function change(field: HTMLInputElement | HTMLSelectElement, setting: StyleSetting, unit = ""): Promise<void> {
    delete field.dataset.typing;
    if (!view) return;
    // Waits only if it must: DocumentFile counts on the value being set at once.
    if (view.composing) await view.finishComposition();
    message = "";
    const value = field.value.trim();
    const error = value === "" ? "" : view.setStyle(setting, value + unit);
    if (value !== "" && error === null) return;
    // Not taken: show what the file has.
    field.value = String(shown(setting) ?? "");
    if (error) message = error;
  }

  function shown(setting: StyleSetting): string | number | null | undefined {
    switch (setting) {
      case "font":
        return font;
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
    if (!view) return;
    if (view.composing) await view.finishComposition();
    const error = view.resetStyle();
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

{#snippet number(setting: StyleSetting, label: string, unit: string, min: number, max: number, step: number)}
  <label for={`style-${setting}`}>{label}</label>
  <span class="field">
    <input
      id={`style-${setting}`}
      type="number"
      {min}
      {max}
      {step}
      value={shown(setting)}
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

<section class="style" aria-label="Style">
  <h3>Style of this file</h3>
  <div class="settings">
    <label for="style-font">Font</label>
    <select
      id="style-font"
      value={font}
      disabled={locked}
      onkeydown={onListKey}
      onkeypress={onListKey}
      onchange={(e) => chooseFont(e.currentTarget)}
    >
      {#each fonts as name (name)}
        <option value={name}>{name}</option>
      {/each}
    </select>
    {@render number("size", "Size", "pt", 6, 72, 1)}
    {@render number("indent", "First-line indent", settings.unit, 0, settings.unit === "in" ? 2 : 5.08, 0.1)}
    {@render number("line-spacing", "Line spacing", "", 1, 3, 0.05)}
    {@render number("paragraph-spacing", "Space after paragraphs", "pt", 0, 72, 1)}
  </div>
  <button type="button" disabled={locked || (style?.isDefault ?? true)} onclick={reset}>Use the defaults</button>

  <div class="messages" role="status">
    {#if style?.problem}
      <p>
        The style cannot be read or changed, because the header at the top of this file
        {style.problem === "invalid" ? "is not valid YAML" : "is not a plain list of entries"}. The text can still be
        edited, and the header stays as it is.
      </p>
    {/if}
    {#if missing && style}
      <p>{style.font} is not installed here, so {FALLBACK} is shown in its place. The file keeps {style.font}.</p>
    {/if}
    {#each style?.unusable ?? [] as setting (setting)}
      <p>Lexi cannot use the {NAMES[setting]} in this file, so the default is shown. Changing it here replaces it.</p>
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
