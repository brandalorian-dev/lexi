// Projects on disk, Lexi's records of them and the folder dialog, through Tauri.

import { open } from "@tauri-apps/plugin-dialog";
import { call, needsApp } from "./backend";
import type { NewPlace } from "./project";
import type { ProjectBackend } from "./projects";

const placeArgs = ({ folder, after }: NewPlace) => ({ folder, after: after?.split("/").pop() ?? null });

export const tauriProjects: ProjectBackend = {
  open: (root) => call("open_project", { root }),
  read: (root) => call("read_project", { root }),
  create: (parent, name, manuscript) => call("create_project", { parent, name, manuscript }),
  createFile: (root, place, name) => call("create_project_file", { root, name, ...placeArgs(place) }),
  createFolder: (root, place, name) => call("create_project_folder", { root, name, ...placeArgs(place) }),
  rename: (root, path, name) => call("rename_item", { root, path, name }),
  archive: (root, paths) => call("archive_items", { root, paths }),
  restore: (root, paths) => call("restore_items", { root, paths }),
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
