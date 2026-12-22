<script lang="ts">
  // The editor: the page and the caret (M2_PLAN section 3.1).
  import { onMount } from "svelte";
  import { loadEngine } from "../engine";
  import { EditorView, NO_STATS, type ViewStats } from "./view";

  interface Props {
    /** Called with the view once the engine has loaded and an empty document is open. */
    onready: (view: EditorView) => void;
    stats?: ViewStats;
  }

  let { onready, stats = $bindable(NO_STATS) }: Props = $props();

  let host: HTMLDivElement;
  let caret: HTMLDivElement;
  let error = $state("");

  onMount(() => {
    let created: EditorView | undefined;
    loadEngine()
      .then(() => {
        created = new EditorView(host, caret, (s) => (stats = s));
        created.load("");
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
    contenteditable="true"
    spellcheck="false"
    role="textbox"
    aria-multiline="true"
    aria-label="Document"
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
  }

  .page {
    box-sizing: border-box;
    max-width: 8.5in;
    min-height: 60vh;
    margin: 0 auto;
    padding: 1in;
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 1px 4px var(--shadow);
    font-family: Georgia, Gelasio, serif;
    font-size: 12pt;
    line-height: 1.5;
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
    margin: 0 0 0.6em;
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
    font-size: 18pt;
  }

  .editor :global(h2.block) {
    font-size: 15pt;
  }

  .editor :global(h3.block) {
    font-size: 13.5pt;
  }

  .editor :global(h4.block) {
    font-size: 12pt;
  }

  .editor :global(h5.block) {
    font-size: 11pt;
  }

  .editor :global(h6.block) {
    font-size: 10pt;
  }

  .editor :global(blockquote.block) {
    margin-left: 2em;
    margin-right: 2em;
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
