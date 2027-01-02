<script lang="ts">
  // Asks what is to happen to the links and texts when a name or a rank changes (M4_PLAN 3.4,
  // docs/profiles/character.md section 4). What follows from the answer is in renaming.ts.
  import { tick } from "svelte";
  import MomentPick from "./MomentPick.svelte";
  import { isChanged, shownLines, type NameAnswer, type NameChoice, type NameLine, type NameQuestion } from "./renaming";

  let dialog: HTMLDialogElement;
  let question = $state.raw<NameQuestion | null>(null);
  let answer: ((answer: NameAnswer | null) => void) | undefined;
  let result: NameAnswer | null = null;

  let choice = $state<NameChoice>("correct");
  let lines: readonly NameLine[] = $state.raw([]);
  let until = $state<string | null>(null);
  let without: ReadonlySet<string> = $state.raw(new Set<string>());
  /** Those that were added here are not in the question. */
  let moments: readonly string[] = $state.raw([]);
  /** So many places have the names without a link; null until they are counted. */
  let mentions = $state<number | null>(null);
  let message = $state("");

  /** By their numbers: a line stays while the user types in it, whatever it says meanwhile. */
  const shown = $derived.by(() => {
    const all = question?.lines ?? [];
    const those = new Set(shownLines(all));
    return new Set(all.flatMap((line, i) => (those.has(line) ? [i] : [])));
  });
  const stays = $derived((question?.others ?? 0) > 0);
  const holders = $derived(choice === "keep" ? (question?.holders.filter((h) => !h.isPast) ?? []) : (question?.holders ?? []));
  const lacksName = $derived(choice === "correct" && lines.some((l, i) => shown.has(i) && l.after.trim() === ""));
  const lacksMoment = $derived(choice === "keep" && until === null);
  const lacksHolders = $derived(choice !== "leave" && (question?.holders.length ?? 0) > 0 && holders.every((h) => without.has(h.path)));

  export function ask(next: NameQuestion): Promise<NameAnswer | null> {
    answer?.(null);
    question = next;
    choice = next.choices[0]?.id ?? "correct";
    [lines, moments, until, without, mentions, message, result] = [next.lines, next.moments, null, new Set(), null, "", null];
    void next
      .mentions()
      .then((count) => {
        if (question === next) mentions = count;
      })
      .catch((error: unknown) => console.error("lexi: the names in the texts could not be counted", error));
    return new Promise((resolve) => {
      answer = resolve;
      if (!dialog.open) dialog.showModal();
      void tick().then(() => dialog.querySelector<HTMLElement>("input[type=radio]:checked")?.focus());
    });
  }

  function onClose(): void {
    const done = answer;
    [answer, question] = [undefined, null];
    done?.(result);
  }

  function submit(e: Event): void {
    e.preventDefault();
    if (lacksName || lacksMoment || lacksHolders) return;
    result = { choice, lines, until, without };
    dialog.close();
  }

  function correct(line: NameLine, after: string): void {
    lines = lines.map((l) => (l === line ? { ...l, after } : l));
  }

  function leave(path: string, isOut: boolean): void {
    const next = new Set(without);
    if (isOut) next.add(path);
    else next.delete(path);
    without = next;
  }

  async function addMoment(name: string): Promise<boolean> {
    message = (await question?.onmoment(name)) ?? "";
    if (message !== "") return false;
    moments = [...moments, name];
    return true;
  }

  const places = (count: number): string => `${count} ${count === 1 ? "place" : "places"}`;
</script>

<dialog bind:this={dialog} onclose={onClose} aria-labelledby="rename-title" aria-describedby="rename-text">
  {#if question}
    <form onsubmit={submit}>
      <h2 id="rename-title">{question.title}</h2>
      <p id="rename-text">{question.text}</p>
      <div class="ways" role="radiogroup" aria-labelledby="rename-title">
        {#each question.choices as { id, label, about } (id)}
          <label>
            <input type="radio" name="rename-choice" value={id} bind:group={choice} aria-describedby={`rename-about-${id}`} />
            <span>{label}<span class="note" id={`rename-about-${id}`}>{about}</span></span>
          </label>
        {/each}
      </div>
      {#if choice === "correct" && shown.size > 0}
        <div class="scroll">
          <table>
            <thead><tr><th>Name</th><th>Before</th><th>After</th><th>In the text</th></tr></thead>
            <tbody>
              {#each lines as line, i (i)}
                {#if shown.has(i)}
                  <tr>
                    <td>{line.label}</td>
                    <td>{line.before}</td>
                    <td>
                      <input
                        type="text"
                        aria-label={`${line.label} after, now ${line.before}`}
                        autocomplete="off"
                        spellcheck="false"
                        value={line.after}
                        oninput={(e) => correct(line, e.currentTarget.value)}
                      />
                    </td>
                    <td>{line.count}{isChanged(line) || line.count === 0 ? "" : ", stay"}</td>
                  </tr>
                {/if}
              {/each}
            </tbody>
          </table>
        </div>
        {#if stays}
          <p class="note">{places(question.others)} with other words {question.others === 1 ? "stays" : "stay"} as {question.others === 1 ? "it is" : "they are"}.</p>
        {/if}
      {/if}
      {#if choice === "correct" && mentions}
        <p class="note" role="status">
          {places(mentions)} in the texts {mentions === 1 ? "has" : "have"} one of these names without a link. Lexi does not change
          {mentions === 1 ? "it" : "them"}.
        </p>
      {/if}
      {#if choice === "keep"}
        <div class="until">
          <span>The old name held until</span>
          <MomentPick label="The old name held until" value={until} {moments} onpick={(moment) => (until = moment)} onmoment={addMoment} />
        </div>
      {/if}
      {#if message}<p class="error" role="alert">{message}</p>{/if}
      {#if choice !== "leave" && holders.length > 0}
        <ul class="scroll" aria-label="Characters with this rank">
          {#each holders as { path, name, about } (path)}
            <li>
              <label>
                <input type="checkbox" checked={!without.has(path)} onchange={(e) => leave(path, !e.currentTarget.checked)} />
                <span>{name}{#if about}<span class="note">{about}</span>{/if}</span>
              </label>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="choices">
        <button type="submit" disabled={lacksName || lacksMoment || lacksHolders}>{question.button}</button>
        <button type="button" onclick={() => dialog.close()}>Cancel</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  dialog {
    width: 34rem;
    max-width: calc(100vw - 4rem);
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
    gap: 0.7rem;
  }

  h2,
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  h2 {
    font-size: 1rem;
  }

  .ways {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  label {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
  }

  label .note {
    display: block;
  }

  .note {
    font-size: 0.85rem;
    color: var(--muted);
  }

  .scroll {
    max-height: 14rem;
    margin: 0;
    padding: 0.3rem 0.5rem;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  ul {
    list-style: none;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }

  th,
  td {
    padding: 0.2rem 0.5rem 0.2rem 0;
    text-align: start;
    overflow-wrap: anywhere;
  }

  th {
    font-size: 0.8rem;
    font-weight: normal;
    color: var(--muted);
  }

  td input {
    box-sizing: border-box;
    width: 100%;
    min-width: 8rem;
    padding: 0.2rem 0.4rem;
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .until {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: baseline;
  }

  .choices {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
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

  button:focus-visible,
  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  dialog :global(select.moment) {
    font: inherit;
  }
</style>
