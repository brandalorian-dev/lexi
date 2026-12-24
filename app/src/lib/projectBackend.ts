// Projects on disk, Lexi's records of them and the folder dialog, through Tauri.

import { open } from "@tauri-apps/plugin-dialog";
import { call, needsApp } from "./backend";
import type { ProjectBackend } from "./projects";

export const tauriProjects: ProjectBackend = {
  open: (root) => call("open_project", { root }),
  read: (root) => call("read_project", { root }),
  create: (parent, name, manuscript) => call("create_project", { parent, name, manuscript }),
  createFile: (root, { folder, after }, name) =>
    call("create_project_file", { root, folder, name, after: after?.split("/").pop() ?? null }),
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
