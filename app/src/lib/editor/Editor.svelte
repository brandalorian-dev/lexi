<script lang="ts">
  // The editor: the page and the caret (M2_PLAN section 3.1). It shows a document once it
  // is given one.
  import { onMount } from "svelte";
  import { loadEngine } from "../engine";
  import { EditorView, NO_STATS, type ViewStats } from "./view";

  interface Props {
    /** Called with the view once the engine has loaded. */
    onready: (view: EditorView) => void;
    stats?: ViewStats;
    /** What a screen reader calls the page. */
    label?: string;
  }

  let { onready, stats = $bindable(NO_STATS), label = "Document" }: Props = $props();

  let host: HTMLDivElement;
  let caret: HTMLDivElement;
  let error = $state("");

  onMount(() => {
    let created: EditorView | undefined;
    loadEngine()
      .then(() => {
        created = new EditorView(host, caret, (s) => (stats = s));
        onready(created);
      })
      .catch((e: unknown) => (error = String(e)));
    return () => created?.destroy();
  });
</script>

{#if error}
  <p class="error">The engine did not load: {error}</p>
{/if}

<div class="frame">
  <div
    class="page editor"
    bind:this={host}
    hidden
    contenteditable="true"
    spellcheck="false"
    role="textbox"
    aria-multiline="true"
    aria-label={label}
    tabindex="0"
  ></div>
  <div class="caret" bind:this={caret} hidden aria-hidden="true"></div>
</div>

<style>
  .error {
    color: #b3261e;
    text-align: center;
  }

  .frame {
    position: relative;
    width: 100%;
    /* For the margins of the page. */
    container-type: inline-size;
  }

  .page {
    box-sizing: border-box;
    /* The file's style (ADR-0012) and the zoom, which the view sets. Zoom is part of
       every size rather than a transform, so that text and caret stay sharp. */
    --zoom: 1;
    max-width: calc(8.5in * var(--zoom));
    min-height: 60vh;
    margin: 0 auto;
    /* In a narrow pane the margins shrink before the lines do. The last value is the
       real margin of a page of 8.5in with lines of 6.5in. */
    --margin: clamp(1.5rem, calc((100cqw - 6.5in * var(--zoom)) / 2), calc(1in * var(--zoom)));
    padding: calc(1in * var(--zoom)) var(--margin);
    /* The view keeps the reader's place itself (keepPlace), as WebKitGTK does not. */
    overflow-anchor: none;
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 1px 4px var(--shadow);
    font-family: var(--font, Georgia), Gelasio, serif;
    font-size: calc(var(--size, 12pt) * var(--zoom));
    line-height: calc(1.2 * var(--line-spacing, 1.25));
    outline: none;
  }

  /* Lexi draws its own caret; the native one is hidden except while an input
     method composes, when the webview needs to show where it is writing. */
  .editor {
    caret-color: transparent;
  }

  .editor:global(.composing) {
    caret-color: auto;
  }

  .editor :global(.block) {
    white-space: pre-wrap;
    overflow-wrap: break-word;
    margin: 0 0 calc(var(--paragraph-spacing, 0pt) * var(--zoom));
  }

  .editor :global(.paragraph) {
    text-indent: calc(var(--indent, 0pt) * var(--zoom));
  }

  /* As in printed novels, a new start is not indented. */
  .editor :global(.paragraph:first-child),
  .editor :global(.heading + .paragraph),
  .editor :global(.sceneBreak + .paragraph) {
    text-indent: 0;
  }

  .editor :global(h1.block),
  .editor :global(h2.block),
  .editor :global(h3.block),
  .editor :global(h4.block),
  .editor :global(h5.block),
  .editor :global(h6.block) {
    font-weight: normal;
    margin: 0.4em 0 0.8em;
  }

  .editor :global(h1.block) {
    font-size: 1.5em;
  }

  .editor :global(h2.block) {
    font-size: 1.25em;
  }

  .editor :global(h3.block) {
    font-size: 1.125em;
  }

  .editor :global(h4.block) {
    font-size: 1em;
  }

  .editor :global(h5.block) {
    font-size: 0.92em;
  }

  .editor :global(h6.block) {
    font-size: 0.83em;
  }

  .editor :global(blockquote.block) {
    /* Of the file's size, also for a quote that has its own. */
    --quote: calc(2 * var(--size, 12pt) * var(--zoom));
    margin-left: var(--quote);
    margin-right: var(--quote);
  }

  /* Around a quote, a scene break and a raw block there is space in every style. */
  .editor :global(.quote + .block:not(.quote)),
  .editor :global(.block:not(.quote) + .quote) {
    margin-top: 0.6em;
  }

  .editor :global(.sceneBreak),
  .editor :global(.raw) {
    margin: 0.6em 0;
  }

  .editor :global(.sceneBreak) {
    text-align: center;
    user-select: none;
  }

  .editor :global(.sceneBreak)::after {
    content: "*   *   *";
  }

  .editor :global(pre.raw) {
    font-family: ui-monospace, monospace;
    font-size: 0.85em;
    color: var(--muted);
    background: var(--chrome);
    padding: 0.3em 0.5em;
    border-left: 3px solid var(--border);
    border-radius: 3px;
    cursor: default;
  }

  .editor :global(pre.raw)::before {
    content: attr(data-label);
    display: block;
    font: 0.85em system-ui, sans-serif;
    margin-bottom: 0.3em;
  }

  .editor :global(.block.selected) {
    background: color-mix(in srgb, var(--accent) 30%, transparent);
  }

  .editor :global(.caret-on) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .editor :global(.b) {
    font-weight: bold;
  }

  .editor :global(.i) {
    font-style: italic;
  }

  .editor :global(.u) {
    text-decoration: underline;
  }

  .editor :global(.s) {
    text-decoration: line-through;
  }

  .editor :global(.u.s) {
    text-decoration: underline line-through;
  }

  .editor :global(.link) {
    color: var(--accent);
  }

  .editor :global(.link.web) {
    text-decoration: underline dotted;
    text-underline-offset: 0.15em;
  }

  /* One that leads nowhere, or to several files. */
  .editor :global(.link.nowhere),
  .editor :global(.link.unclear) {
    color: var(--muted);
    text-decoration: underline dashed;
    text-underline-offset: 0.15em;
  }

  .editor :global(.link.unclear) {
    color: var(--accent);
  }

  /* While Ctrl is held. */
  .editor:global(.following.over-mention),
  .editor:global(.following) :global(.link) {
    cursor: pointer;
  }

  .caret {
    position: absolute;
    width: 2px;
    background: var(--ink);
    pointer-events: none;
  }

  /* After a pause the caret flashes slowly instead of blinking fast. */
  .caret:global(.idle) {
    animation: caret-flash 1.6s ease-in-out infinite;
  }

  @keyframes caret-flash {
    0%,
    45% {
      opacity: 1;
    }
    55%,
    95% {
      opacity: 0.15;
    }
    100% {
      opacity: 1;
    }
  }
</style>
