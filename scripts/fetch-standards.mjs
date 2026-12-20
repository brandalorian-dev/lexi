#!/usr/bin/env node
// Downloads the ODF 1.4 and EPUB 3.3 documents into docs/standards/ (git-ignored).
// OASIS files are checked against SHA-256 sums; W3C pages are updated in place by W3C,
// so they have no sum. Files that already match are skipped, so the script is safe to re-run.
//
// Usage: node scripts/fetch-standards.mjs [--force]

import { createHash } from "node:crypto";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const target = join(root, "docs", "standards");
const force = process.argv.includes("--force");

const ODF = "https://docs.oasis-open.org/office/OpenDocument/v1.4";

/** @type {{ url: string, path: string, sha256?: string }[]} */
export const files = [
  {
    url: `${ODF}/os/part1-introduction/OpenDocument-v1.4-os-part1-introduction.pdf`,
    path: "OpenDocument-v1.4-os-part1-introduction.pdf",
    sha256: "733fe4ef567d16047c89af83828c0d9b43e9e4ad2f75727e3a1bac2fec53573d",
  },
  {
    url: `${ODF}/os/part2-packages/OpenDocument-v1.4-os-part2-packages.pdf`,
    path: "OpenDocument-v1.4-os-part2-packages.pdf",
    sha256: "1b3be1f38e324534dcc74bf7db118ec9130a438ab0002aeca4ccd88f13dd52cb",
  },
  {
    url: `${ODF}/os/part3-schema/OpenDocument-v1.4-os-part3-schema.pdf`,
    path: "OpenDocument-v1.4-os-part3-schema.pdf",
    sha256: "fb39ddc51424ec960578dae93dbb68d808bdd83bfddb2a348c1073889a2cdc9c",
  },
  {
    url: `${ODF}/os/part4-formula/OpenDocument-v1.4-os-part4-formula.pdf`,
    path: "OpenDocument-v1.4-os-part4-formula.pdf",
    sha256: "c49a0cf2cd8c57606875807aeb4b6a6fd8e0666754c937019375c142699baabd",
  },
  {
    url: `${ODF}/errata01/os/OpenDocument-v1.4-errata01-os.pdf`,
    path: "OpenDocument-v1.4-errata01-os.pdf",
    sha256: "625742f13152bfab037e4b0ead8a7bb14a6c7439a579aebf1dccb651e154494f",
  },
  {
    url: `${ODF}/os/schemas/OpenDocument-v1.4-schema.rng`,
    path: "schemas/OpenDocument-v1.4-schema.rng",
    sha256: "4034ec6be29205d5fc1ee5f42468ac6ef824287b3aba6d9289032af4fafbda7f",
  },
  {
    url: `${ODF}/os/schemas/OpenDocument-v1.4-manifest-schema.rng`,
    path: "schemas/OpenDocument-v1.4-manifest-schema.rng",
    sha256: "f96e1fe95f4e3609717a307c28e2fe0654c890fe70ea03eb8a53caa20b684782",
  },
  {
    url: `${ODF}/os/schemas/OpenDocument-v1.4-dsig-schema.rng`,
    path: "schemas/OpenDocument-v1.4-dsig-schema.rng",
    sha256: "e8a22d312eeaaa53068f4f84f7f4abd46312d9e18519452049a69cf496995305",
  },
  {
    url: `${ODF}/os/schemas/OpenDocument-v1.4-metadata.owl`,
    path: "schemas/OpenDocument-v1.4-metadata.owl",
    sha256: "82c6a6b8bc3f522fcc665004ba44d93e03964a26636e583abee7dc79cebcb2f3",
  },
  {
    url: `${ODF}/os/schemas/OpenDocument-v1.4-package-metadata.owl`,
    path: "schemas/OpenDocument-v1.4-package-metadata.owl",
    sha256: "77c3ef1a16593a062300808f61e642750d183f2150455d81077d16eccbc848f9",
  },
  { url: "https://www.w3.org/TR/epub-33/", path: "epub/epub-33.html" },
  { url: "https://www.w3.org/TR/epub-rs-33/", path: "epub/epub-rs-33.html" },
];

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

async function readIfExists(path) {
  try {
    return await readFile(path);
  } catch (err) {
    if (err.code === "ENOENT") return null;
    throw err;
  }
}

async function fetchOne({ url, path, sha256: expected }) {
  const dest = join(target, path);
  const shown = relative(root, dest).replaceAll("\\", "/");

  const existing = await readIfExists(dest);
  if (existing && !force) {
    if (!expected) return `kept     ${shown}`;
    if (sha256(existing) === expected) return `ok       ${shown}`;
  }

  const response = await fetch(url, { redirect: "follow" });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());

  if (expected && sha256(bytes) !== expected) {
    throw new Error(`${url}: checksum mismatch (got ${sha256(bytes)}, expected ${expected})`);
  }

  await mkdir(dirname(dest), { recursive: true });
  const partial = `${dest}.partial`;
  await writeFile(partial, bytes);
  await rename(partial, dest);
  return `${existing ? "replaced" : "fetched "} ${shown}`;
}

let failed = 0;
for (const file of files) {
  try {
    console.log(await fetchOne(file));
  } catch (err) {
    failed++;
    console.error(`FAILED   ${file.path}: ${err.message}`);
  }
}
if (failed) {
  console.error(`${failed} file(s) failed.`);
  process.exit(1);
}
