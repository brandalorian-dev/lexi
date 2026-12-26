#!/usr/bin/env node
// Collects the license notices of everything that is built into the app (M3_PLAN section
// 3.10), and writes them to app/dist/licenses/third-party.txt. The About window shows that
// file, and the download has a copy.
//
// Usage: node scripts/licenses.mjs, after `vite build`, for the system it runs on.
//
// Included are the Rust libraries of the app and of the engine, the Rust standard library,
// the JavaScript that Vite put in the bundle (from the list that Vite writes) and the font.
// It stops when a license is not on the list below or a library comes without a license text
// that can be found: someone must look then.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "app", "dist");

/** Licenses that allow Lexi to be given to others with a notice only. */
const ALLOWED = new Set([
  "0BSD", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0",
  "CC0-1.0", "ISC", "MIT", "MIT-0", "MPL-2.0", "OFL-1.1", "Unicode-3.0", "Unlicense", "Zlib",
]);

/** Licenses whose text names nobody, so that it is the same for all, and how it starts. */
const NAMELESS = { "MPL-2.0": /^Mozilla Public License/i, "BSL-1.0": /^Boost Software License/i };

const LICENSE_FILE = /^(licen[sc]e|copying|copyright|notice|unlicense)(?!.*\.rs$)/i;
/** A folder with nothing but license texts, whatever their names. */
const LICENSE_FOLDER = /^\.?licen[sc]es?$/i;
/** Not part of what is built. */
const NOT_BUILT = new Set(["tests", "benches", "examples", "target", "node_modules", ".git"]);
/** The same for one library: Lexi uses the system's libdbus, not the copy that comes along. */
const NOT_BUILT_IN = { "libdbus-sys": "vendor" };

/** What a real license text has in it, unlike a file that only says where the texts are. */
const LICENSE_WORDING = new RegExp(
  [
    "Permission is hereby granted",
    "Permission to use, copy, modify",
    "Redistribution and use in source and binary forms",
    "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
    "Mozilla Public License Version 2\\.0",
    "This software is provided 'as-is'",
    "This is free and unencumbered software",
    "CC0 1\\.0 Universal",
    "SIL OPEN FONT LICENSE",
  ].join("|").replace(/ /g, "\\s+"),
  "i",
);

function fail(message) {
  console.error(`licenses: ${message}`);
  process.exit(1);
}

function output(command, args) {
  const result = spawnSync(command, args, { cwd: root, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  if (result.error || result.status !== 0) {
    fail(`${command} ${args.join(" ")} failed: ${result.error?.message ?? result.stderr}`);
  }
  return result.stdout;
}

/** Whether each part joined by AND offers a license from the list. */
function isAllowed(expression) {
  return expression.split(/\s+AND\s+/).every((part) =>
    part
      .replace(/[()]/g, "")
      .split(/\s+OR\s+|\s*\/\s*/)
      .some((id) => ALLOWED.has(id.trim())),
  );
}

const read = (path) => readFileSync(path, "utf8").replace(/\r\n?/g, "\n").trim();

/**
 * The license texts in a library's folder, and the one its description names. Also those
 * further down: they are for code in it that comes from elsewhere.
 */
function textsIn(library, folder, named) {
  const files = new Set();
  const look = (path) => {
    for (const entry of readdirSync(path, { withFileTypes: true })) {
      const inner = join(path, entry.name);
      if (entry.isDirectory()) {
        if (!NOT_BUILT.has(entry.name) && relative(folder, inner) !== NOT_BUILT_IN[library]) look(inner);
      } else if (LICENSE_FILE.test(entry.name) || LICENSE_FOLDER.test(basename(path))) files.add(inner);
    }
  };
  look(folder);
  if (named && existsSync(join(folder, named))) files.add(join(folder, named));
  return [...files].sort().map(read);
}

const repositoryOf = ({ repository }) =>
  (repository?.url ?? repository)?.replace(/^git\+/, "").replace(/(\.git)?\/*$/, "");

/** The Rust libraries that end up in the app or in the engine. */
function crates() {
  const host = output("rustc", ["-vV"]).match(/^host: (.+)$/m)[1];
  const found = new Map();
  for (const [start, target] of [["lexi-app", host], ["lexi-wasm", "wasm32-unknown-unknown"]]) {
    const metadata = JSON.parse(
      output("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target]),
    );
    const packages = new Map(metadata.packages.map((p) => [p.id, p]));
    const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
    const open = [metadata.packages.find((p) => p.name === start).id];
    const seen = new Set(open);
    while (open.length > 0) {
      const id = open.pop();
      const p = packages.get(id);
      // Lexi's own have no source.
      if (p.source !== null) found.set(id, p);
      for (const { pkg, dep_kinds } of nodes.get(id).deps) {
        // Not those that only tests and build scripts use.
        if (seen.has(pkg) || !dep_kinds.some(({ kind }) => kind === null)) continue;
        seen.add(pkg);
        open.push(pkg);
      }
    }
  }
  return [...found.values()].map((p) => ({
    name: p.name,
    version: p.version,
    license: p.license ?? "",
    source: `https://crates.io/crates/${p.name}/${p.version}`,
    repository: repositoryOf(p),
    authors: p.authors,
    texts: textsIn(p.name, dirname(p.manifest_path), p.license_file),
  }));
}

const hasLicense = ({ texts }) => texts.some((text) => LICENSE_WORDING.test(text));

/** Finds a text for the libraries that come without one, or only with a pointer to it. */
function complete(libraries, mit) {
  const complete = libraries.filter(hasLicense);
  const ids = (license) => license.split(/ OR |\//).map((id) => id.trim()).sort().join();
  for (const library of libraries.filter((l) => !hasLicense(l))) {
    const { name, license, repository, authors = [], texts } = library;
    const sibling = complete.find((l) => repository && l.repository === repository && ids(l.license) === ids(license));
    const same = NAMELESS[license] && complete.flatMap((l) => l.texts).find((text) => NAMELESS[license].test(text));
    if (sibling) library.texts = [...texts, ...sibling.texts];
    else if (same) library.texts = [...texts, same];
    // What it says itself must be read first.
    else if (texts.length > 0) fail(`${name} (${license}) only says where its license text is`);
    else if (/\bMIT\b/.test(license) && !/ AND /.test(license)) {
      const holders = authors.length > 0 ? authors.map((a) => a.replace(/\s*<.*>/, "")).join(", ") : `the ${name} authors`;
      library.texts = [`MIT License\n\nCopyright (c) ${holders}\n\n${mit}`];
    } else fail(`${name} (${license}) comes without a license text`);
  }
}

/** The Rust standard library, whose notices come with the compiler. */
function standardLibrary(folder) {
  const path = join(folder, "COPYRIGHT-library.html");
  if (!existsSync(path)) fail(`${path} is missing`);
  const plain = (html) =>
    html
      .replace(/<(style|script|head)\b[\s\S]*?<\/\1>/g, "")
      .replace(/<[^>]*>/g, "")
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&quot;/g, '"')
      .replace(/&#x([0-9a-f]+);/gi, (_, code) => String.fromCodePoint(parseInt(code, 16)))
      .replace(/&#(\d+);/g, (_, code) => String.fromCodePoint(Number(code)))
      .replace(/&nbsp;/g, " ")
      .replace(/&amp;/g, "&")
      .replace(/^[ \t]+|[ \t]+$/gm, "")
      .replace(/\n{3,}/g, "\n\n")
      .trim();
  // The license texts of its parts, hundreds of copies of the same few, on their own.
  const texts = [];
  const text = read(path).replace(/<pre>([\s\S]*?)<\/pre>/g, (_, inner) => {
    texts.push(plain(inner));
    return "(with the other texts of the Rust standard library)";
  });
  if (texts.length === 0) fail(`${path} is not as expected`);
  const code = [plain(text), ...texts].join("\n").match(/&(#\w+|[a-z]+);/i);
  if (code) fail(`${path} has an HTML code that is not translated: ${code[0]}`);
  return {
    name: "Rust standard library",
    version: output("rustc", ["--version"]).split(" ")[1],
    license: "MIT OR Apache-2.0",
    source: "https://github.com/rust-lang/rust",
    texts: [plain(text), ...texts],
  };
}

/** What Vite put in the bundle: it lists that itself (vite.config.ts). */
function scripts() {
  const list = join(dist, ".vite", "license.json");
  if (!existsSync(list)) fail("run `vite build` first");
  const found = JSON.parse(readFileSync(list, "utf8")).map(({ name, version, identifier, text }) => {
    const about = join(root, "app", "node_modules", name, "package.json");
    return {
      name,
      version,
      license: identifier ?? "",
      source: `https://www.npmjs.com/package/${name}/v/${version}`,
      repository: existsSync(about) ? repositoryOf(JSON.parse(readFileSync(about, "utf8"))) : undefined,
      texts: text ? [text.replace(/\r\n?/g, "\n").trim()] : [],
    };
  });
  if (!found.some(({ name }) => name === "svelte")) fail("Vite's list lacks Svelte, so it cannot be right");
  return found;
}

const rustDocs = join(output("rustc", ["--print", "sysroot"]).trim(), "share", "doc", "rust");
const mitText = read(join(rustDocs, "licenses", "MIT.txt"));
const permission = mitText.indexOf("Permission is hereby granted");
if (permission < 0) fail("the MIT license text is not as expected");

const libraries = [...crates(), ...scripts()];
complete(libraries, mitText.slice(permission));
const all = [
  ...libraries,
  standardLibrary(rustDocs),
  {
    name: "Gelasio",
    version: "(font)",
    license: "OFL-1.1",
    source: "https://github.com/SorkinType/Gelasio",
    texts: [read(join(root, "app", "public", "licenses", "Gelasio-OFL.txt"))],
  },
].sort((a, b) => (a.name.toLowerCase() < b.name.toLowerCase() ? -1 : a.name.toLowerCase() > b.name.toLowerCase() ? 1 : 0));

const refused = all.filter(({ license }) => !isAllowed(license));
if (refused.length > 0) {
  fail(`look at these licenses first: ${refused.map((l) => `${l.name} (${l.license || "none"})`).join(", ")}`);
}

const pointers = all.filter((l) => !hasLicense(l));
if (pointers.length > 0) {
  fail(`no real license text found for: ${pointers.map((l) => `${l.name} (${l.license})`).join(", ")}`);
}

// Many have the very same text, so each text is there once, with those it belongs to.
const texts = new Map();
for (const { name, version, texts: own } of all) {
  for (const text of own) {
    const key = text.replace(/\s+/g, " ");
    const entry = texts.get(key) ?? { text, users: [] };
    if (!entry.users.includes(`${name} ${version}`)) entry.users.push(`${name} ${version}`);
    texts.set(key, entry);
  }
}

const line = "=".repeat(78);
const parts = [
  "Third-party notices for Lexi\n\n" +
    "Lexi is built with the libraries and the font listed here. Their license texts follow.\n" +
    "The source code of each is at the address next to it.",
  all.map(({ name, version, license, source }) => `${name} ${version}\n    ${license}\n    ${source}`).join("\n"),
  ...[...texts.values()].map(({ text, users }) => `${line}\n${users.join(", ")}\n${line}\n\n${text}`),
];
mkdirSync(join(dist, "licenses"), { recursive: true });
writeFileSync(join(dist, "licenses", "third-party.txt"), `${parts.join("\n\n")}\n`);
// Only for this script; the app would carry it along.
rmSync(join(dist, ".vite"), { recursive: true });
console.log(`licenses: ${all.length} libraries, ${texts.size} texts`);
