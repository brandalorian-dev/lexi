<script lang="ts">
  // Asks for what a new project needs: its name, the folder it goes in and its first
  // manuscript (M3_PLAN section 3.4).
  import { fileName, FileError, reason } from "./files";
  import type { Projects } from "./projects";

  interface Props {
    projects: Projects | undefined;
    /** Opens the project that was made, with its first file. */
    onmade: (root: string, first: string | null) => void;
  }

  let { projects, onmade }: Props = $props();

  let dialog: HTMLDialogElement;
  let nameField: HTMLInputElement;
  let name = $state("");
  let folder = $state("");
  let manuscript = $state("");
  let error = $state("");
  let making = $state(false);

  export async function open(): Promise<void> {
    if (!projects || dialog.open) return;
    name = "";
    manuscript = "Book One";
    error = "";
    dialog.showModal();
    nameField.focus();
    const likely = await projects.likelyFolder().catch(() => null);
    // The user may have been faster.
    folder ||= likely ?? "";
  }

  async function choose(): Promise<void> {
    const picked = await projects?.pickFolder("Folder for the new project", folder.trim() || undefined).catch(() => null);
    if (picked) folder = picked;
  }

  async function make(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!projects || making) return;
    making = true;
    error = "";
    try {
      const { root, first } = await projects.create(folder.trim(), name.trim(), manuscript);
      dialog.close();
      onmade(root, first);
    } catch (e) {
      const exists = e instanceof FileError && e.kind === "exists";
      error = exists
        ? `There is something with this name in ${fileName(folder.trim())} already.`
        : `The project could not be made: ${e instanceof FileError ? e.message : reason(e)}`;
    } finally {
      making = false;
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="new-project-title">
  <form onsubmit={make}>
    <h2 id="new-project-title">New project</h2>
    <label for="project-name">Name</label>
    <input id="project-name" bind:this={nameField} bind:value={name} spellcheck="false" autocomplete="off" />
    <label for="project-folder">Make it in this folder</label>
    <span class="folder">
      <input id="project-folder" bind:value={folder} spellcheck="false" autocomplete="off" />
      <button type="button" onclick={choose}>Choose…</button>
    </span>
    <label for="project-manuscript">First manuscript</label>
    <input
      id="project-manuscript"
      bind:value={manuscript}
      spellcheck="false"
      autocomplete="off"
      placeholder="None"
    />
    <p class="hint">Lexi makes a folder with the project's name, and in it the folders for your manuscripts, the compendium and research.</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="choices">
      <button type="submit" disabled={making || !name.trim() || !folder.trim()}>Create project</button>
      <button type="button" onclick={() => dialog.close()}>Cancel</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: 30rem;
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

  form {
    display: flex;
    flex-direction: column;
  }

  h2 {
    margin: 0 0 0.25rem;
    font-size: 1rem;
  }

  label {
    margin: 0.6rem 0 0.2rem;
  }

  input {
    min-width: 0;
    padding: 0.3rem 0.4rem;
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .folder {
    display: flex;
    gap: 0.5rem;
  }

  .folder input {
    flex: 1;
  }

  .hint {
    margin: 0.75rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
  }

  .error {
    margin: 0.75rem 0 0;
    color: #d1242f;
    overflow-wrap: anywhere;
  }

  .choices {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }

  button {
    font: inherit;
    padding: 0.3rem 0.8rem;
    color: var(--text);
    background: var(--chrome);
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  button:focus,
  input:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
