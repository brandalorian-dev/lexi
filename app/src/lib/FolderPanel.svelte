<script lang="ts">
  // What a folder says about itself (M4_PLAN sections 3.1 and 3.10), beside its cards or for the
  // card of a folder. App.svelte makes another one of these for each folder.
  import { onDestroy } from "svelte";
  import AbstractField from "./AbstractField.svelte";
  import type { AboutChange } from "./cards";
  import "./details.css";
  import type { ProjectItem } from "./project";
  import WordsField from "./WordsField.svelte";

  interface Props {
    folder: ProjectItem;
    /** Returns why it could not, if so. */
    onabout: (path: string, change: AboutChange) => Promise<string | null>;
    /** It could not, and this is not there any more to say so. */
    onlost: (path: string, message: string) => void;
    /** The user has given up an abstract that could not be saved. */
    ongiveup: (path: string) => void;
  }

  let { folder, onabout, onlost, ongiveup }: Props = $props();

  // svelte-ignore state_referenced_locally
  const { path } = folder;
  let message = $state("");
  let isGone = false;
  onDestroy(() => (isGone = true));

  async function change(what: AboutChange): Promise<boolean> {
    const error = await onabout(path, what);
    message = error ?? "";
    if (error !== null && isGone) onlost(path, error);
    return error === null;
  }
</script>

<section class="details" aria-label="Details of the folder" data-file-panel data-types-on>
  <h3>{folder.name}</h3>
  <p class="message" role="status">{message}</p>
  <div class="part">
    <label for="folder-abstract">Abstract</label>
    <AbstractField id="folder-abstract" label="Abstract" text={folder.summary?.trim() ?? ""} ontake={(summary) => change({ summary })} ongiveup={() => ongiveup(path)} />
  </div>
  <WordsField id="folder-tags" label="Tags" hint="Add a tag" words={folder.tags} onset={(tags) => change({ tags })} />
</section>

<style>
  h3 {
    margin-bottom: 0.6rem;
    overflow-wrap: anywhere;
  }

  .message {
    margin: 0;
    font-size: 0.85rem;
    color: #b3261e;
  }

  .message:not(:empty) {
    margin-bottom: 0.6rem;
  }

  :global([data-theme="dark"]) .message {
    color: #f2b8b5;
  }
</style>
