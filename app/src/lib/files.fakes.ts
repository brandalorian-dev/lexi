// Stand-ins for a document and the disk, for the tests of files.ts and tabs.ts.

import type { AboutChange } from "./cards";
import type { Bond, LinkChange } from "./details";
import type { StyleValues } from "./engine";
import { FileError, type Expect, type FileBackend, type LinkChanges, type MomentNames, type Rework } from "./files";
import type { NameEntry } from "./names";
import type { Copy, CopyStore } from "./recovery";
import type { Spot } from "./session";
import type { TabDocument } from "./tabs";

/** A page without an engine: its Markdown is the text itself. */
export class FakeView implements TabDocument {
  revision = 0;
  text = "";
  /** Text an input method has not committed. */
  preedit = "";
  /** The engine crashed: every call throws. */
  crashed = false;
  get composing(): boolean {
    return this.preedit !== "";
  }
  async finishComposition(): Promise<void> {
    if (!this.composing) return;
    const { preedit } = this;
    this.preedit = "";
    this.type(preedit);
  }
  /** A value typed in the style panel that its field has not given yet. */
  field = "";
  commitField(): void {
    if (this.field === "") return;
    const { field } = this;
    this.field = "";
    this.type(field);
  }
  /** Its links stand in the text here, all without a kind. */
  names: NameEntry[] = [];
  get metadata() {
    return { names: this.names, links: Array.from(this.text.matchAll(/\[\[(.*?)\]\]/g), ([, target = ""]) => ({ target, kind: null, note: null, after: null, until: null })) };
  }
  changeLinks(targets: readonly string[], { kind }: Bond, change: LinkChange): string | null {
    if (this.text.startsWith("locked")) return "it is locked";
    if (kind !== null || !("into" in change)) return null;
    const { into } = change;
    this.text = this.text.replace(/\[\[(.*?)\]\]/g, (link, target) => (targets.includes(target) ? (into === null ? "" : link) : link));
    this.revision++;
    this.onChange?.();
    return null;
  }
  onChange: (() => void) | null = null;
  spot: Spot | null = null;
  comeBackTo(spot: Spot): void {
    this.spot = spot;
  }
  defaults: StyleValues = {};
  setDefaults(values: StyleValues): void {
    this.defaults = values;
  }
  destroyed = false;
  destroy(): void {
    this.destroyed = true;
  }
  /** Types in the page. */
  type(text: string): void {
    this.text += text;
    this.revision++;
    this.onChange?.();
  }
  /** How often it was given the focus. */
  focused = 0;
  focus(): void {
    this.focused++;
  }
  returnFocus(): void {
    this.focused++;
  }
  markdown(): string {
    if (this.crashed) throw new Error("recursive use of an object");
    return this.text;
  }
  /** The title of a fake text is its first line, if that starts with "#". */
  followTitle(_before: string, after: string): void {
    const [title = ""] = /^#.*\n/.exec(after) ?? [];
    this.text = title + this.text.replace(/^#.*\n/, "");
  }
  /** A moment stands in the text as "@Book 1;". */
  setMoment(moment: string | null, _moments: readonly string[]): string | null {
    if (this.text.startsWith("locked")) return "it is locked";
    this.type(moment === null ? "" : `@${moment};`);
    return null;
  }
  /** The abstract stands in the text as "~A storm~". */
  setAbout(change: AboutChange): string | null {
    if (this.text.startsWith("locked")) return "it is locked";
    this.type("summary" in change ? `~${change.summary}~` : `#${change.tags.join("#")}`);
    return null;
  }
  followMoment([from, to]: MomentNames): void {
    this.text = this.text.replaceAll(`@${from};`, `@${to};`);
    this.revision++;
    this.onChange?.();
  }
  explainsMoment(before: string, after: string, [from, to]: MomentNames): boolean {
    return before.replaceAll(`@${from};`, `@${to};`) === after;
  }
  /** Links that an undo would bring back. */
  undoneLinks: string[] = [];
  followLinks(links: LinkChanges): void {
    const now = new Map(links);
    this.text = this.text.replace(/\[\[(.*?)\]\]/g, (whole, name: string) => (now.has(name) ? `[[${now.get(name)}]]` : whole));
    this.undoneLinks = this.undoneLinks.map((name) => now.get(name) ?? name);
    this.revision++;
    this.onChange?.();
  }
  /** A link shows its words here as "[[name]](words)", or none. A header is what comes before "---". */
  followRework({ links: entries }: Rework, links: LinkChanges, header: readonly [string, string] | null): void {
    if (this.text.startsWith("broken")) throw new Error("cannot follow");
    this.text = this.text.replace(/\[\[(.*?)\]\]\((.*?)\)/g, (whole, name: string, shown: string) => {
      const entry = entries.find(({ targets }) => targets.includes(name));
      if (!entry) return whole;
      if (entry.words === null) return shown;
      return `[[${name}]](${new Map(entry.words).get(shown) ?? shown})`;
    });
    if (header) this.text = header[1].replace(/---.*$/s, "") + this.text.replace(/^.*?(?=---)/s, "");
    this.followLinks(links);
  }
  /** Spaces at the end say nothing. */
  adopt(text: string): boolean {
    if (this.text.trimEnd() !== text.trimEnd()) return false;
    this.text = text;
    return true;
  }
  takeLinks(before: string, after: string): boolean {
    const link = /\[\[(.*?)\]\]/g;
    const names = [...after.matchAll(link)].map(([whole]) => whole);
    const bare = (text: string): string => text.replace(link, "[[]]");
    if (bare(before) !== bare(after) || (this.text.match(link) ?? []).length !== names.length) return false;
    this.text = this.text.replace(link, () => names.shift() ?? "");
    this.revision++;
    this.onChange?.();
    return true;
  }
  linkNames(): string[] {
    return [...this.text.matchAll(/\[\[(.*?)\]\]/g)].map(([, name = ""]) => name).concat(this.undoneLinks);
  }
  /** Spaces at the end say nothing. */
  explains(before: string, after: string, links: LinkChanges): boolean {
    const view = new FakeView();
    view.text = before;
    view.followTitle(before, after);
    view.followLinks(links);
    return view.text.trimEnd() === after.trimEnd();
  }
  /** How often it was loaded again. */
  reloads = 0;
  reload(text: string): void {
    if (this.crashed) throw new Error("recursive use of an object");
    this.reloads++;
    this.load(text);
  }
  load(text: string): void {
    this.crashed = false;
    this.preedit = "";
    this.text = text;
    this.revision++;
  }
}

/** Copies for after a crash, in memory. */
export class FakeCopies implements CopyStore {
  kept = new Map<number, Copy>();
  fail = false;
  async keep(id: number, copy: Copy): Promise<void> {
    await Promise.resolve();
    if (this.fail) throw new FileError("other", "full");
    this.kept.set(id, copy);
  }
  async drop(id: number): Promise<void> {
    await Promise.resolve();
    this.kept.delete(id);
  }
  /** The texts, of all documents. */
  get texts(): string[] {
    return [...this.kept.values()].map((c) => c.text);
  }
}

/** A disk in memory. A file's version is its text. */
export class FakeDisk implements FileBackend {
  files = new Map<string, string>();
  writes = 0;
  /** The files that were read, in order. */
  reads: string[] = [];
  fail: FileError | null = null;
  picked: string | null = null;
  /** Links to other files. */
  links = new Map<string, string>();
  /** Runs while a file operation is under way. */
  during: (() => void) | null = null;

  private async pass(): Promise<void> {
    await Promise.resolve();
    this.during?.();
    this.during = null;
    if (this.fail) throw this.fail;
  }
  async read(path: string) {
    this.reads.push(path);
    await this.pass();
    const text = this.files.get(path);
    if (text === undefined) throw new FileError("missing", "missing");
    return { text, version: text };
  }
  /** Two spellings of a path lead to the same file. */
  async identity(path: string): Promise<string> {
    return (this.links.get(path) ?? path).toLowerCase();
  }
  async findSame(paths: readonly string[], version: string): Promise<string[]> {
    await this.pass();
    return paths.filter((p) => this.files.get(p) === version);
  }
  async check(path: string, version: string): Promise<void> {
    await this.pass();
    const text = this.files.get(path);
    if (text === undefined) throw new FileError("missing", "missing");
    if (text !== version) throw new FileError("changed", "changed");
  }
  async write(path: string, text: string, expected: Expect): Promise<string> {
    if (expected.kind === "same") await this.check(path, expected.version);
    else await this.pass();
    if (expected.kind === "new" && this.files.has(path)) throw new FileError("exists", "exists");
    this.files.set(path, text);
    this.writes++;
    return text;
  }
  pickOpen = async (): Promise<string | null> => this.picked;
  pickSave = async (): Promise<string | null> => this.picked;
}
