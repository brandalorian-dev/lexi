// Projects on disk, Lexi's records of them and the folder dialog, through Tauri.

import { open } from "@tauri-apps/plugin-dialog";
import { call, needsApp } from "./backend";
import { namesForNew } from "./names";
import type { MoveTo, NewPlace } from "./project";
import type { ProjectBackend } from "./projects";
import { titleKind } from "./titles";

const nameOf = (path: string): string => path.replace(/^.*\//, "");
const placeArgs = ({ folder, after }: NewPlace) => ({ folder, after: after === null ? null : nameOf(after) });
const moveArgs = ({ folder, place }: MoveTo) => ({
  folder,
  place: place === null || place === "first" ? place : { after: nameOf(place.after) },
});

export const tauriProjects: ProjectBackend = {
  open: (root) => call("open_project", { root }),
  release: (root) => call("release_project", { root }),
  read: (root) => call("read_project", { root }),
  watch: (root) => call("watch_project", { root }),
  create: (parent, name, manuscript) => call("create_project", { parent, name, manuscript }),
  createFile: (root, place, name, names) => {
    // The backend knows whether it is a character, and uses them only then.
    const parts = namesForNew(name.replace(/\.(md|markdown)$/i, ""), titleKind);
    return call("create_project_file", { root, name, names, parts, ...placeArgs(place) });
  },
  createFolder: (root, place, name) => call("create_project_folder", { root, name, ...placeArgs(place) }),
  rename: (root, path, name, names) => call("rename_item", { root, path, name, names }),
  move: (root, paths, to, names) => call("move_items", { root, paths, names, ...moveArgs(to) }),
  sort: (root, folder) => call("sort_folder", { root, folder }),
  setStyle: (root, changes) => call("set_project_style", { root, changes }),
  undo: (root, undo, names) => call("undo_operation", { root, undo, names }),
  archive: (root, paths, names) => call("archive_items", { root, paths, names }),
  restore: (root, paths, names) => call("restore_items", { root, paths, names }),
  catchUp: (root, names) => call("catch_up_links", { root, names }),
  lookUp: (root, path, targets) => call("look_up_links", { root, path, targets }),
  findEntries: (root, query, types) => call("find_entries", { root, query, types }),
  findFiles: (root, query) => call("find_files", { root, query }),
  whereLinksLead: (root, targets) => call("where_links_lead", { root, targets }),
  lookAtLink: (root, target) => call("look_at_link", { root, target }),
  readCards: (root, paths) => call("read_cards", { root, paths }),
  readKeywords: (root) => call("read_keywords", { root }),
  lookAtMentions: (root, path) => call("look_at_mentions", { root, path }),
  linkTargetFor: (root, path) => call("link_target_for", { root, path }),
  changeLinks: (root, path, to, bond, change) => call("change_links", { root, path, to, bond, change }),
  lookAtMoments: (root) => call("look_at_moments", { root }),
  changeMoments: (root, change) => call("change_moments", { root, change }),
  setMoment: (root, path, moment) => call("set_moment", { root, path, moment }),
  changeAbout: (root, path, change) => call("change_about", { root, path, change }),
  addNameKind: (root, path, { name, usage, pattern }) => call("add_name_kind", { root, path, name, usage, pattern }),
  lookAtCompendiumName: (root, name) => call("look_at_compendium_name", { root, name }),
  renameCompendium: (root, name, names) => call("rename_compendium", { root, name, names }),
  addRelationship: (root, name, other) => call("add_relationship", { root, name, other }),
  lookAtEntry: (root, path) => call("look_at_entry", { root, path }),
  lookAtMembers: (root, organization) => call("look_at_members", { root, organization }),
  lookAtLinksInto: (root, paths) => call("look_at_links_into", { root, paths }),
  countMentions: (root, names) => call("count_mentions", { root, names }),
  changeEntries: (root, action, changes, names) => call("change_entries", { root, action, changes, names }),
  remove: (root, paths) => call("delete_items", { root, paths }),
  recent: () => call("recent_projects"),
  isThere: (root) => call("project_is_there", { root }),
  forget: (root) => call("forget_project", { root }),
  leave: (root, session) => call("leave_project", { root, session }),
  likelyFolder: () => call("projects_folder"),
  async pickFolder(title, start) {
    needsApp();
    return open({ title, directory: true, multiple: false, ...(start && { defaultPath: start }) });
  },
};
