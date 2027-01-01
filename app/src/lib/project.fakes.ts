// A small project for the tests of project.ts and projects.ts.

import type { ProjectItem, ProjectStyle } from "./project";

export const NO_STYLE: ProjectStyle = { settings: {}, unusable: [], problem: null };

export function text(path: string, name = path.replace(/^.*\/|\.md$/g, "")): ProjectItem {
  return { name, path, kind: "text", fixed: false, entry: false, items: [], summary: null, tags: [], problems: [] };
}

export function folder(path: string, items: readonly ProjectItem[] = [], fixed = false): ProjectItem {
  return { name: path.replace(/^.*\//, ""), path, kind: "folder", fixed, entry: false, items, summary: null, tags: [], problems: [] };
}

export function sampleItems(): ProjectItem[] {
  const one = folder("Publications/One", [
    text("Publications/One/Start.md"),
    folder("Publications/One/Part", [text("Publications/One/Part/In.md")]),
    text("Publications/One/End.md", "End?"),
  ]);
  return [
    folder("Publications", [one], true),
    folder("Research", [], true),
    folder("Archive", [text("Archive/Old.md")], true),
  ];
}
