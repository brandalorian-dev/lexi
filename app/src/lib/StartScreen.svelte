<script lang="ts">
  // What shows at start, and whenever neither a project nor a file is open (M3_PLAN 3.4).
  import { FILE_COMMANDS, isAvailable, NEW_PROJECT, OPEN_PROJECT, type CommandContext } from "./commands";
  import type { ProjectsState } from "./projects";

  interface Props {
    projects: ProjectsState;
    context: CommandContext;
    onopen: (root: string) => void;
    onforget: (root: string) => void;
  }

  let { projects, context, onopen, onforget }: Props = $props();

  const SINGLE_FILE = FILE_COMMANDS.slice(0, 2);
</script>

{#snippet button(command: (typeof FILE_COMMANDS)[number], label: string)}
  <button
    type="button"
    title={command.keys[0]}
    disabled={!isAvailable(command, context)}
    onclick={() => command.run(context)}>{label}</button
  >
{/snippet}

<section class="start" aria-label="Start">
  <h1>Lexi</h1>
  <div class="commands">
    {@render button(NEW_PROJECT, NEW_PROJECT.label)}
    {@render button(OPEN_PROJECT, OPEN_PROJECT.label)}
  </div>

  {#if projects.recent.length > 0}
    <h2>Recent projects</h2>
    <ul>
      {#each projects.recent as { root, name } (root)}
        <li>
          <button type="button" class={["recent", { gone: projects.gone.has(root) }]} onclick={() => onopen(root)}>
            <span class="name">{name}{projects.gone.has(root) ? " (not found)" : ""}</span>
            <span class="root">{root}</span>
          </button>
          <button
            type="button"
            class="forget"
            aria-label={`Remove ${name} from the list`}
            title="Remove from the list. The files stay."
            onclick={() => onforget(root)}>✕</button
          >
        </li>
      {/each}
    </ul>
  {/if}

  <h2>A single file</h2>
  <div class="commands">
    {#each SINGLE_FILE as command (command.name)}
      {@render button(command, command.name === "newFile" ? "New file" : "Open file…")}
    {/each}
  </div>
</section>

<style>
  .start {
    box-sizing: border-box;
    width: 100%;
    max-width: 34rem;
    margin: 2rem auto;
  }

  h1 {
    margin: 0 0 1rem;
    font-size: 1.6rem;
  }

  h2 {
    margin: 1.5rem 0 0.5rem;
    font-size: 0.95rem;
    color: var(--muted);
  }

  .commands {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  button {
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
  }

  .commands button {
    padding: 0.4rem 1rem;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    gap: 0.25rem;
    margin-bottom: 0.25rem;
  }

  .recent {
    flex: 1;
    min-width: 0;
    padding: 0.4rem 0.75rem;
    text-align: left;
  }

  .recent span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .recent.gone .name {
    color: var(--muted);
  }

  .root {
    font-size: 0.85rem;
    color: var(--muted);
  }

  .forget {
    padding: 0 0.6rem;
    background: transparent;
    border-color: transparent;
  }

  button:hover:enabled {
    border-color: var(--accent);
  }
</style>
