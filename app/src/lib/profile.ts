// The profile of an entry of the Compendium: what its page shows in place of a text, made from
// what is filled in in its form (M4_PLAN section 3.9). Nothing can be changed there.

import type { BlockData, FieldData } from "./engine";
import { groupsCalled, linesOf, otherField, profileSections, type FormField, type FormKey } from "./forms";

/** A field that is filled in. */
export interface ProfileField {
  readonly name: string;
  /** Null if it is no text. */
  readonly text: string | null;
  /** Its lines, if each stands for itself. */
  readonly lines: readonly string[] | null;
  /** It has a paragraph of its own. */
  readonly long: boolean;
  /** It is called like its section, so it needs no name. */
  readonly isPlain: boolean;
}

export interface ProfileGroup {
  readonly title: string;
  readonly fields: readonly ProfileField[];
}

export interface ProfilePart {
  readonly name: string;
  /** It stands under the one before it that is not inner. */
  readonly inner: boolean;
  readonly fields: readonly ProfileField[];
  readonly groups: readonly ProfileGroup[];
}

/** So long is a text that stands beside its name at most. */
const SHORT = 90;

function fieldOf({ name, one, long }: FormField, value: string | null, section: string): ProfileField {
  const text = value?.trim() ?? null;
  return {
    name,
    text,
    lines: one !== undefined && text !== null ? linesOf(text) : null,
    long: long === true || (text !== null && (text.length > SHORT || text.includes("\n"))),
    isPlain: name === section,
  };
}

const isFilled = ({ value, groups }: FieldData): boolean => groups.length > 0 || value === null || value.trim() !== "";

/** What one called `name` is, as groups of a form, with the fields in the order of the form. */
function groupsOf(name: string, groups: ReadonlyArray<readonly FieldData[]>): ProfileGroup[] {
  const form = groupsCalled(name);
  const order = form?.fields.map((f) => f.name) ?? [];
  const place = ({ name }: FieldData): number => (order.includes(name) ? order.indexOf(name) : order.length);
  return groups.map((group, i) => {
    const fields = group.filter(isFilled).sort((a, b) => place(a) - place(b));
    const first = fields.find((f) => f.name === order[0]);
    return {
      title: first?.value?.trim() || `${form?.one ?? name} ${i + 1}`,
      fields: fields.filter((f) => f !== first).map((f) => fieldOf({ name: f.name, hint: "" }, f.value, "")),
    };
  });
}

/** What is filled in, in the sections of the form. Those with nothing in them are left out. */
export function profileOf(form: FormKey, fields: readonly FieldData[]): ProfilePart[] {
  const values = new Map(fields.filter(isFilled).map((f) => [f.name, f] as const));
  const known = new Set<string>();
  const parts = profileSections(form).map((section): ProfilePart => {
    const own = section.fields.flatMap((field) => {
      known.add(field.name);
      const there = values.get(field.name);
      return there ? [fieldOf(field, there.value, section.name)] : [];
    });
    if (section.groups) known.add(section.groups.field);
    const there = section.groups && values.get(section.groups.field);
    // Another program can have put a text there.
    const text = there && there.groups.length === 0 ? [fieldOf({ name: section.groups?.field ?? "", hint: "" }, there.value, section.name)] : [];
    return { name: section.name, inner: section.inner === true, fields: [...own, ...text], groups: there ? groupsOf(there.name, there.groups) : [] };
  });
  const others = [...values.values()].filter((f) => !known.has(f.name));
  const other: ProfilePart = {
    name: "Other",
    inner: false,
    fields: others.filter((f) => f.groups.length === 0).map((f) => fieldOf(otherField(form, f.name), f.value, "Other")),
    groups: others.flatMap((f) => groupsOf(f.name, f.groups)),
  };
  const all = [...parts, other];
  const has = (part: ProfilePart | undefined): boolean => part !== undefined && part.fields.length + part.groups.length > 0;
  /** What stands under a heading needs it, also if the heading itself has nothing. */
  const hasInner = (at: number): boolean => {
    for (let i = at + 1; all[i]?.inner; i++) if (has(all[i])) return true;
    return false;
  };
  return all.filter((part, i) => has(part) || (!part.inner && hasInner(i)));
}

/** Whether the text of an entry says something: headings alone do not. */
export function hasNotes(blocks: readonly BlockData[]): boolean {
  return blocks.some((b) => b.kind === "raw" || (b.kind !== "heading" && b.kind !== "sceneBreak" && b.text.trim() !== ""));
}
