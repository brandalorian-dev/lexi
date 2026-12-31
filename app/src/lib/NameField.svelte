<script lang="ts">
  // The field for the name of an item or of a new one, in the tree or on a card.
  import { untrack } from "svelte";
  import type { Naming } from "./projects";

  interface Props {
    naming: Naming;
    /** `away`: the user clicked somewhere else, which keeps the focus. */
    onname: (name: string, away: boolean) => void;
    oncancel: (away: boolean) => void;
    /** What has been typed so far. */
    ontyped?: (name: string) => void;
  }

  let { naming, onname, oncancel, ontyped }: Props = $props();

  /** The mouse was pressed just now, which is about to take the focus from the field. */
  let pressed = false;

  function onMouseDown(): void {
    pressed = true;
    setTimeout(() => (pressed = false), 0);
  }

  function onKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    // Enter and Escape may belong to an input method.
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === "Enter") {
      e.preventDefault();
      if (!e.repeat) onname(e.currentTarget.value, false);
    } else if (e.key === "Escape") {
      e.preventDefault();
      oncancel(false);
    }
  }

  /**
   * A click elsewhere finishes the name, or gives it up if it was refused already. Any other
   * way to lose the focus (a shortcut, another program) leaves the field as it is.
   */
  function onBlur(e: FocusEvent & { currentTarget: HTMLInputElement }): void {
    if (!pressed) return;
    if (naming.error) oncancel(true);
    else onname(e.currentTarget.value, true);
  }

  let field: HTMLInputElement | undefined = $state();
  const asked = $derived(naming.asked);
  /** The field has its name in it already. */
  let isFilled = false;
  $effect(() => {
    if (!asked || !field) return;
    field.focus();
    field.scrollIntoView({ block: "nearest" });
    // The item is another object each time the tree is read. That must not take the focus.
    const what = untrack(() => naming.what);
    if (typeof what !== "object" || isFilled) return;
    isFilled = true;
    const { name, kind } = what;
    field.value = name;
    // The ending of a picture stays unless the user changes it.
    const dot = kind === "other" ? name.lastIndexOf(".") : 0;
    field.setSelectionRange(0, dot > 0 ? dot : name.length);
  });

  const label = $derived(typeof naming.what === "object" ? `New name of ${naming.what.name}` : `Name of the new ${naming.what}`);
</script>

<svelte:window onmousedowncapture={onMouseDown} />

<div class="naming" role="none" data-keeps-focus>
  <input
    aria-label={label}
    aria-invalid={naming.error !== null}
    aria-describedby="naming-error"
    placeholder="Name"
    spellcheck="false"
    bind:this={field}
    oninput={(e) => ontyped?.(e.currentTarget.value)}
    onkeydown={onKey}
    onblur={onBlur}
  />
  <p id="naming-error" role="alert">{naming.error ?? ""}</p>
</div>

<style>
  input {
    box-sizing: border-box;
    width: 100%;
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--accent);
    border-radius: 4px;
  }

  p {
    margin: 0;
    font-size: 0.85rem;
    color: #d1242f;
  }
</style>
