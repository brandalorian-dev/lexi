// WebdriverIO configuration for the automated input tests (M1_PLAN section 3.6),
// following Tauri's WebDriver guide. tauri-driver starts the built app and
// forwards the session to the webview's own driver: WebKitWebDriver on Linux,
// msedgedriver (matching the WebView2 version) on Windows.
//
// Build the app first (`pnpm tauri build --debug --no-bundle`), then run
// `pnpm e2e` from `app/`. On Linux without a display, wrap it in `xvfb-run -a`.
//
// Environment:
//   TAURI_DRIVER         path to tauri-driver (default ~/.cargo/bin/tauri-driver)
//   LEXI_NATIVE_DRIVER   path to the webview's driver, if it is not on PATH
//   LEXI_APP             path to the app (default target/debug/lexi-app)
//   LEXI_SAMPLE          folder with the large sample project (budgets.e2e.js)

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const exe = process.platform === "win32" ? ".exe" : "";
const application =
  process.env.LEXI_APP ?? path.resolve(here, "..", "..", "target", "debug", `lexi-app${exe}`);
const tauriDriverPath =
  process.env.TAURI_DRIVER ?? path.resolve(os.homedir(), ".cargo", "bin", `tauri-driver${exe}`);

/** @type {import("node:child_process").ChildProcess | undefined} */
let tauriDriver;
let exiting = false;

function closeTauriDriver() {
  exiting = true;
  tauriDriver?.kill();
  tauriDriver = undefined;
}

for (const signal of ["exit", "SIGINT", "SIGTERM", "SIGHUP", "SIGBREAK"]) {
  process.on(signal, () => {
    closeTauriDriver();
    if (signal !== "exit") process.exit(1);
  });
}

/** A project with a manuscript of four files, for the tests of the Explorer. */
function sampleProject() {
  const root = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "lexi-e2e-")), "My Saga");
  const book = path.join(root, "Publications", "Book");
  fs.mkdirSync(book, { recursive: true });
  fs.writeFileSync(path.join(root, "lexi.yaml"), "format: 1\nname: My Saga\n");
  const names = ["start", "storm", "calm", "end"];
  for (const name of names) fs.writeFileSync(path.join(book, `${name}.md`), `This is ${name}.\n`);
  fs.writeFileSync(path.join(book, "folder.yaml"), `order:\n${names.map((n) => `  - ${n}.md\n`).join("")}`);
  return root;
}

// For the tests that start another one.
process.env.LEXI_APP = application;

export const config = {
  hostname: "127.0.0.1",
  port: 4444,
  specs: [path.join(here, "specs", "**", "*.e2e.js")],
  maxInstances: 1,
  capabilities: [
    {
      maxInstances: 1,
      "tauri:options": { application },
    },
  ],
  logLevel: "warn",
  reporters: ["spec"],
  framework: "mocha",
  mochaOpts: {
    ui: "bdd",
    // The timing spec plays 1,500 keystrokes in a 50,000-word document.
    timeout: 300_000,
  },
  waitforTimeout: 5_000,
  connectionRetryTimeout: 60_000,
  connectionRetryCount: 3,

  beforeSession(_config, _capabilities, specs) {
    // The file tests start Lexi with a file, and find its path here too. The
    // others start without one.
    const wantsFile = specs.some((spec) => /files\.e2e|raw\.e2e|tabs\.e2e/.test(spec));
    if (wantsFile) {
      const folder = fs.mkdtempSync(path.join(os.tmpdir(), "lexi-e2e-"));
      process.env.LEXI_OPEN = path.join(folder, "chapter.md");
      // A byte order mark and Windows line endings, which saving must keep.
      fs.writeFileSync(process.env.LEXI_OPEN, "\ufeffFirst\r\n\r\nSecond\r\n");
    } else if (specs.some((spec) => /(cards|details|entries|explorer|halves|keywords|layout|links|many|moments|move|names|sections|split|views|watch|recovery)\.e2e/.test(spec))) {
      process.env.LEXI_OPEN = sampleProject();
    } else if (process.env.LEXI_SAMPLE && specs.some((spec) => spec.includes("budgets.e2e"))) {
      process.env.LEXI_OPEN = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "lexi-e2e-")), "Large sample");
      fs.cpSync(path.join(process.env.LEXI_SAMPLE, "Large sample"), process.env.LEXI_OPEN, { recursive: true });
    } else {
      process.env.LEXI_OPEN = "";
    }
    // Lexi's records of projects: not the user's own.
    process.env.LEXI_DATA = fs.mkdtempSync(path.join(os.tmpdir(), "lexi-e2e-data-"));
    const args = process.env.LEXI_NATIVE_DRIVER
      ? ["--native-driver", process.env.LEXI_NATIVE_DRIVER]
      : [];
    exiting = false;
    tauriDriver = spawn(tauriDriverPath, args, {
      stdio: [null, process.stdout, process.stderr],
      // The app inherits this: the tests use the debug panel.
      env: { ...process.env, LEXI_DEBUG: "1" },
    });
    tauriDriver.on("error", (error) => {
      console.error("tauri-driver did not start:", error);
      process.exit(1);
    });
    tauriDriver.on("exit", (code) => {
      if (!exiting) {
        console.error("tauri-driver exited unexpectedly with code", code);
        process.exit(1);
      }
    });
  },

  afterSession() {
    closeTauriDriver();
    // The folders made in beforeSession.
    if (process.env.LEXI_DATA) fs.rmSync(process.env.LEXI_DATA, { recursive: true, force: true });
    if (process.env.LEXI_OPEN) fs.rmSync(path.dirname(process.env.LEXI_OPEN), { recursive: true, force: true });
  },
};
