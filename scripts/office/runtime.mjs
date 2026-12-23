// Build-time imports are bundled; installed apps require only the Deno sidecar.
import * as docx from "docx";
import ExcelJS from "exceljs";
import pptxgen from "pptxgenjs";
import JSZip from "jszip";
import { XMLParser, XMLValidator } from "fast-xml-parser";
import { mkdir, readFile, writeFile, stat, readdir, access, rm } from "node:fs/promises";
import { createHash } from "node:crypto";
import { resolve, dirname, basename, extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn } from "node:child_process";

export { docx, ExcelJS, pptxgen, JSZip };
export const runtimeVersion = "1";
const MAX_FILE_BYTES = 128 * 1024 * 1024;
const MAX_XML_BYTES = 32 * 1024 * 1024;
const MAX_TOTAL_XML_BYTES = 128 * 1024 * 1024;
const parser = new XMLParser({
  ignoreAttributes: false,
  preserveOrder: true,
  trimValues: false,
  parseTagValue: false,
});

function tree(xml) {
  const convert = (items) =>
    items.flatMap((item) => {
      if ("#text" in item) return [{ name: "#text", text: String(item["#text"]) }];
      const name = Object.keys(item).find((key) => key !== ":@");
      return name ? [{ name, attrs: item[":@"] ?? {}, children: convert(item[name] ?? []) }] : [];
    });
  return { name: "root", children: convert(parser.parse(xml)) };
}
const local = (name) => name.split(":").at(-1);
function descendants(node, name) {
  const result = [];
  for (const child of node.children ?? []) {
    if (local(child.name) === name) result.push(child);
    for (const match of descendants(child, name)) result.push(match);
  }
  return result;
}
const attr = (node, name) =>
  Object.entries(node?.attrs ?? {}).find(([key]) => local(key.replace(/^@_/, "")) === name)?.[1];
function text(node) {
  if (node.name === "#text") return node.text;
  if (local(node.name) === "tab") return "\t";
  if (["br", "cr"].includes(local(node.name))) return "\n";
  return (node.children ?? []).map(text).join("");
}
async function readBytes(path) {
  const size = (await stat(path)).size;
  if (size > MAX_FILE_BYTES)
    throw new Error("Office file exceeds 128 MiB; split or use a streaming reader.");
  const bytes = await readFile(path);
  if (bytes.length > MAX_FILE_BYTES) throw new Error("Office file exceeds 128 MiB");
  return bytes;
}
async function loadZip(path, withBytes = false, bytes) {
  bytes ??= await readBytes(path);
  const zip = await JSZip.loadAsync(bytes);
  let total = 0;
  for (const entry of Object.values(zip.files)) {
    const bytes = entry._data?.uncompressedSize ?? 0;
    if (bytes > MAX_XML_BYTES) throw new Error(`Office ZIP member exceeds 32 MiB: ${entry.name}`);
    total += bytes;
    if (total > MAX_TOTAL_XML_BYTES)
      throw new Error("Office ZIP expands beyond 128 MiB; use a streaming reader.");
  }
  return withBytes ? { zip, bytes } : zip;
}
async function xmlPart(zip, name) {
  const entry = zip.file(name);
  if (!entry) throw new Error(`Missing OOXML part: ${name}`);
  // Check declared uncompressed size before allocation, then enforce the decoded limit.
  if (entry._data?.uncompressedSize > MAX_XML_BYTES) throw new Error(`XML part too large: ${name}`);
  const xml = await entry.async("string");
  if (Buffer.byteLength(xml) > MAX_XML_BYTES) throw new Error(`XML part too large: ${name}`);
  const validity = XMLValidator.validate(xml);
  if (validity !== true) throw new Error(`Invalid XML in ${name}: ${validity.err.msg}`);
  return xml;
}
function relationshipMap(root) {
  return new Map(
    descendants(root, "Relationship").map((node) => [
      String(attr(node, "Id")),
      String(attr(node, "Target")),
    ]),
  );
}
function partPath(base, target) {
  const parts = target.startsWith("/") ? [] : base.split("/").slice(0, -1);
  for (const part of target.split("/")) {
    if (part === "..") parts.pop();
    else if (part && part !== ".") parts.push(part);
  }
  return parts.join("/");
}
function bounds(options) {
  const offset = Math.max(1, Math.floor(Number(options.offset) || 1));
  const limit = Math.min(500, Math.max(1, Math.floor(Number(options.limit) || 100)));
  return { offset, limit };
}
function windowRecords(records, options, metadata, total = records.length, windowed = false) {
  const { offset, limit } = bounds(options);
  return {
    ...metadata,
    total,
    offset,
    records: windowed ? records : records.slice(offset - 1, offset - 1 + limit),
    nextOffset: offset - 1 + limit < total ? offset + limit : null,
  };
}

/** Read saved Office files as addressable records, not unstructured XML dumps. */
export async function readOffice(path, options = {}) {
  path = resolve(path);
  if (Array.isArray(options.windows))
    return { windows: await readOfficeBatch(path, options.windows) };
  return (await readOfficeBatch(path, [options]))[0];
}

// The read-only service keeps just the last small snapshot. Match actual bytes even
// when an editor replaces a file without changing size or timestamp.
let recent;
export async function readOfficeBatch(path, windows) {
  if (!Array.isArray(windows) || !windows.length || windows.length > 64)
    throw new Error("Expected 1–64 Office windows");
  path = resolve(path);
  const bytes = await readBytes(path);
  const hit = recent?.path === path && bytes.equals(recent.bytes);
  if (!hit) recent = undefined;
  const zip = hit ? recent.zip : await loadZip(path, false, bytes);
  const cache = hit ? recent.cache : new Map();
  if (
    !hit &&
    process.argv[2] === "serve" &&
    Object.values(zip.files).reduce(
      (size, entry) => size + (entry._data?.uncompressedSize ?? 0),
      0,
    ) <=
      8 * 1024 * 1024
  )
    recent = { path, bytes, zip, cache };
  const output = [];
  for (const options of windows) {
    if (!options || typeof options !== "object" || Array.isArray(options))
      throw new Error("Invalid Office window");
    output.push(await readWindow(path, zip, options, cache));
  }
  return output;
}
async function readWindow(path, zip, options, cache) {
  const extension = extname(path).toLowerCase();
  async function part(name) {
    if (!cache.has(name)) cache.set(name, tree(await xmlPart(zip, name)));
    return cache.get(name);
  }
  if ([".docx", ".dotx"].includes(extension)) {
    if (cache.has("wordRecords"))
      return windowRecords(cache.get("wordRecords"), options, cache.get("wordMeta"));
    const body = descendants(await part("word/document.xml"), "body")[0];
    const records = [];
    for (const node of body?.children ?? []) {
      if (local(node.name) === "p")
        records.push({
          kind: "paragraph",
          index: records.length + 1,
          text: text(node),
          style: attr(descendants(node, "pStyle")[0], "val"),
        });
      if (local(node.name) === "tbl")
        records.push({
          kind: "table",
          index: records.length + 1,
          rows: descendants(node, "tr").map((row) =>
            (row.children ?? [])
              .filter((cell) => local(cell.name) === "tc")
              .map((cell) => descendants(cell, "p").map(text).join("\n")),
          ),
        });
    }
    const meta = {
      format: "docx",
      path,
      warnings: [
        "Saved file only; drawings, headers, footers, comments and revisions require inspecting additional OOXML parts.",
      ],
    };
    cache.set("wordRecords", records);
    cache.set("wordMeta", meta);
    return windowRecords(records, options, meta);
  }
  if ([".xlsx", ".xlsm"].includes(extension)) {
    const strings =
      cache.get("strings") ??
      (zip.file("xl/sharedStrings.xml")
        ? descendants(await part("xl/sharedStrings.xml"), "si").map(text)
        : []);
    cache.set("strings", strings);
    const workbook = await part("xl/workbook.xml");
    const relationships = relationshipMap(await part("xl/_rels/workbook.xml.rels"));
    const sheets = descendants(workbook, "sheet").map((sheet) => ({
      name: String(attr(sheet, "name")),
      part: partPath("xl/workbook.xml", relationships.get(String(attr(sheet, "id"))) ?? ""),
    }));
    const records = [];
    const { offset, limit } = bounds(options);
    let total = 0;
    for (const sheet of sheets.filter((sheet) => !options.sheet || sheet.name === options.sheet)) {
      const key = "cells:" + sheet.part;
      if (!cache.has(key)) cache.set(key, descendants(await part(sheet.part), "c"));
      const cells = cache.get(key);
      const first = Math.max(0, offset - 1 - total);
      const last = Math.min(cells.length, offset - 1 + limit - total);
      total += cells.length;
      for (const cell of cells.slice(first, Math.max(first, last))) {
        const type = attr(cell, "t");
        const raw = text(descendants(cell, "v")[0] ?? {});
        const formula = descendants(cell, "f")[0];
        const value =
          type === "s"
            ? strings[Number(raw)]
            : type === "inlineStr"
              ? text(descendants(cell, "is")[0] ?? {})
              : type === "b"
                ? raw === "1"
                : raw;
        records.push({
          sheet: sheet.name,
          address: attr(cell, "r"),
          type: type ?? "n",
          value,
          ...(formula ? { formula: text(formula), formulaAttributes: formula.attrs } : {}),
        });
      }
    }
    if (options.sheet && !sheets.some((sheet) => sheet.name === options.sheet))
      throw new Error(`Worksheet not found: ${options.sheet}`);
    return windowRecords(
      records,
      options,
      {
        format: "xlsx",
        path,
        sheets: sheets.map((sheet) => sheet.name),
        warnings: [
          "Formula values are cached; dates may be serial numbers. This reader does not recalculate.",
          ...(extension === ".xlsm"
            ? [
                "Macro-enabled workbook: do not rewrite with ExcelJS; preserve VBA and unsupported parts via targeted OOXML edits.",
              ]
            : []),
        ],
      },
      total,
      true,
    );
  }
  if (extension === ".pptx") {
    const presentation = await part("ppt/presentation.xml");
    const relationships = relationshipMap(await part("ppt/_rels/presentation.xml.rels"));
    const slides = descendants(presentation, "sldId").map((slide) =>
      partPath(
        "ppt/presentation.xml",
        relationships.get(
          String(Object.entries(slide.attrs ?? {}).find(([key]) => key.endsWith(":id"))?.[1]),
        ) ?? "",
      ),
    );
    const records = [];
    const { offset, limit } = bounds(options);
    const total = options.slide
      ? Number.isInteger(Number(options.slide)) && slides[Number(options.slide) - 1]
        ? 1
        : 0
      : slides.length;
    const first = options.slide ? Number(options.slide) - 1 : offset - 1;
    const last = options.slide
      ? offset === 1
        ? first + 1
        : first
      : Math.min(slides.length, first + limit);
    for (let index = first; total && index < last; index++) {
      if (options.slide && Number(options.slide) !== index + 1) continue;
      const slide = await part(slides[index]);
      records.push({
        slide: index + 1,
        part: slides[index],
        paragraphs: descendants(slide, "p").map(text).filter(Boolean),
      });
    }
    return windowRecords(
      records,
      options,
      {
        format: "pptx",
        path,
        slideCount: slides.length,
        warnings: ["Text extraction does not prove visual layout; render slides before delivery."],
      },
      total,
      true,
    );
  }
  throw new Error(
    `Unsupported Office extension: ${extension}; convert legacy .doc/.xls/.ppt first.`,
  );
}

/** ZIP/XML integrity validation, not a complete OOXML schema or layout validator. */
export async function validateOffice(path) {
  const { zip, bytes } = await loadZip(path, true);
  // Check CRC only after inspecting declared uncompressed sizes.
  await JSZip.loadAsync(bytes, { checkCRC32: true });
  const extension = extname(path).toLowerCase();
  const required = [
    "[Content_Types].xml",
    "_rels/.rels",
    extension === ".pptx"
      ? "ppt/presentation.xml"
      : [".xlsx", ".xlsm"].includes(extension)
        ? "xl/workbook.xml"
        : "word/document.xml",
  ];
  for (const part of required) if (!zip.file(part)) throw new Error("Missing OOXML part: " + part);
  let count = 0;
  let total = 0;
  for (const entry of Object.values(zip.files).filter(
    (entry) => !entry.dir && /\.(xml|rels)$/.test(entry.name),
  )) {
    total += entry._data?.uncompressedSize ?? 0;
    if (total > MAX_TOTAL_XML_BYTES)
      throw new Error("Office XML exceeds 128 MiB; use a streaming validator.");
    await xmlPart(zip, entry.name);
    count++;
  }
  return {
    path: resolve(path),
    valid: true,
    xmlParts: count,
    scope:
      "ZIP CRC and XML syntax plus required package parts; no schema, formula calculation or visual validation",
  };
}

/** Fill simple templates in one pass. Never overwrite a source or an existing output. */
export async function fillOfficeTemplate(input, output, values) {
  const extension = extname(input).toLowerCase();
  if (
    ![".docx", ".pptx", ".xlsx"].includes(extension) ||
    extname(output).toLowerCase() !== extension
  )
    throw new Error("Use matching DOCX, PPTX or XLSX extensions");
  const entries = Object.entries(values);
  if (!entries.length) throw new Error("Missing template values");
  const { zip, bytes } = await loadZip(input, true);
  let buffer;
  if (extension === ".xlsx") {
    const book = new ExcelJS.Workbook();
    await book.xlsx.load(bytes);
    for (const [key, value] of entries) {
      const match = /^(.+)!([A-Z]{1,3}[1-9]\d{0,6})$/.exec(key);
      const sheet = match && book.getWorksheet(match[1]);
      if (!sheet || Number(match[2].slice(match[2].search(/\d/))) > 1048576)
        throw new Error("Invalid cell: " + key);
      if (
        value !== null &&
        typeof value !== "string" &&
        typeof value !== "boolean" &&
        !Number.isFinite(value)
      )
        throw new Error("Expected a scalar value for " + key);
      const cell = sheet.getCell(match[2]);
      if (cell.master !== cell || cell.formula)
        throw new Error("Protected formula or merged cell: " + key);
      cell.value = value;
    }
    book.calcProperties.fullCalcOnLoad = true;
    buffer = await book.xlsx.writeBuffer();
  } else {
    const missing = new Set(Object.keys(values));
    for (const [key, value] of entries)
      if (!/^[\w.-]+$/.test(key) || typeof value !== "string" || /[\x00-\x1f]/.test(value))
        throw new Error("Invalid placeholder or value: " + key);
    for (const name of Object.keys(zip.files)) {
      if (
        !(extension === ".docx" ? /^word\/document\.xml$/ : /^ppt\/slides\/slide\d+\.xml$/).test(
          name,
        )
      )
        continue;
      const xml = await xmlPart(zip, name);
      const next = xml.replace(/<([wa]):t(?:\s[^>]*)?>([^<]*)<\/\1:t>/g, (run) =>
        run.replace(/\{\{([\w.-]+)\}\}/g, (token, key) => {
          if (!Object.hasOwn(values, key)) return token;
          missing.delete(key);
          return values[key]
            .replaceAll("&", "&amp;")
            .replaceAll("<", "&lt;")
            .replaceAll(">", "&gt;");
        }),
      );
      if (next !== xml) zip.file(name, next);
    }
    if (missing.size) throw new Error("Missing or split placeholder: " + [...missing].join(", "));
    buffer = await zip.generateAsync({ type: "nodebuffer", compression: "DEFLATE" });
  }
  await mkdir(dirname(resolve(output)), { recursive: true });
  await writeFile(output, buffer, { flag: "wx" });
  try {
    return await validateOffice(output);
  } catch (error) {
    await rm(output, { force: true });
    throw error;
  }
}

export async function saveDocx(document, path) {
  await mkdir(dirname(resolve(path)), { recursive: true });
  await writeFile(path, await docx.Packer.toBuffer(document));
  return validateOffice(path);
}
export async function saveWorkbook(workbook, path) {
  if (extname(path).toLowerCase() !== ".xlsx")
    throw new Error(
      "ExcelJS output must be .xlsx; macro preservation requires targeted OOXML editing.",
    );
  workbook.calcProperties.fullCalcOnLoad = true;
  await mkdir(dirname(resolve(path)), { recursive: true });
  await workbook.xlsx.writeFile(path);
  return validateOffice(path);
}
export async function savePresentation(presentation, path) {
  await mkdir(dirname(resolve(path)), { recursive: true });
  await presentation.writeFile({ fileName: resolve(path), compression: true });
  return validateOffice(path);
}

/** Exact installed paths; never search PATH or download a conversion engine. */
async function kitPaths() {
  const local = dirname(fileURLToPath(import.meta.url));
  let root = local;
  try {
    const config = JSON.parse(await readFile(join(local, "kit-path.json"), "utf8"));
    root = config.resourceDirectory;
    if (typeof root !== "string") throw new Error("Invalid Office runtime configuration");
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  const node = join(root, process.platform === "win32" ? "node.exe" : "node");
  const worker = join(root, "kit/worker.mjs");
  try {
    await access(node);
    await access(worker);
  } catch {
    throw new Error(
      "Bundled LibreOffice Kit is missing. Rebuild the Office runtime or reinstall Anya.",
    );
  }
  return { node, worker };
}

async function kitOperation(operation, input, output, timeoutMs, images, pages) {
  if (!Number.isSafeInteger(timeoutMs) || timeoutMs <= 0)
    throw new Error("Office timeout must be a positive integer");
  const { node, worker } = await kitPaths();
  return await new Promise((resolvePromise, reject) => {
    const child = spawn(node, [worker], {
      windowsHide: true,
      stdio: ["pipe", "pipe", "pipe"],
      detached: process.platform !== "win32",
    });
    let stdout = "";
    let stderr = "";
    let failure;
    function terminate() {
      if (process.platform === "win32" && child.pid) {
        const killer = spawn("taskkill.exe", ["/PID", String(child.pid), "/T", "/F"], {
          windowsHide: true,
          stdio: "ignore",
        });
        killer.on("error", () => child.kill());
      } else {
        try {
          process.kill(-child.pid, "SIGKILL");
        } catch {
          child.kill();
        }
      }
    }
    child.stdout.on("data", (data) => {
      stdout += data;
      if (stdout.length > 4 * 1024 * 1024) {
        failure = new Error("Office result exceeds 4 MiB");
        terminate();
      }
    });
    child.stderr.on("data", (data) => {
      stderr = (stderr + data).slice(-16000);
    });
    const timer = setTimeout(
      () => {
        failure = new Error(`Bundled Office operation timed out: ${stderr}`);
        terminate();
      },
      timeoutMs * (operation === "render" ? 2 : 1) + 15000,
    );
    child.once("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.stdin.on("error", (error) => {
      failure ??= error;
    });
    child.once("close", (code) => {
      clearTimeout(timer);
      if (failure) {
        reject(failure);
        return;
      }
      if (code !== 0) {
        reject(new Error(`Bundled LibreOffice Kit failed: ${stderr}`));
        return;
      }
      try {
        resolvePromise(JSON.parse(stdout));
      } catch {
        reject(new Error("Bundled Office engine returned invalid JSON"));
      }
    });
    child.stdin.end(
      JSON.stringify({
        operation,
        input: resolve(input),
        output: resolve(output),
        images,
        pages,
        timeoutMs,
      }),
    );
  });
}

/** Recalculate a fresh XLSX copy using the bundled engine. */
export async function recalculateWorkbook(input, outputDir, { timeoutMs = 120000 } = {}) {
  if (extname(input).toLowerCase() !== ".xlsx")
    throw new Error(
      "Recalculation supports .xlsx copies only; do not convert VBA workbooks silently.",
    );
  const runDir = join(resolve(outputDir), `calc-${crypto.randomUUID()}`);
  await mkdir(runDir, { recursive: true });
  const output = join(runDir, basename(input));
  const result = await kitOperation("recalculate", input, output, timeoutMs);
  await validateOffice(output);
  return {
    ...result,
    path: output,
    note: "Read back formula results and test affected inputs. Excel-specific formulas/features may differ; retain the original.",
  };
}

// Optional, script-local reuse. Check the source and all previously returned files.
const digest = async (path) =>
  createHash("sha256")
    .update(await readFile(path))
    .digest("hex");
let lastPreview;
export async function renderOffice(
  input,
  outputDir,
  { timeoutMs = 120000, pages, reuse = false } = {},
) {
  if (!reuse) return renderFresh(input, outputDir, { timeoutMs, pages });
  const key = JSON.stringify([resolve(input), resolve(outputDir), pages, await digest(input)]);
  const previous = lastPreview;
  if (previous?.key === key) {
    let valid = true;
    for (const [file, hash] of previous.files)
      if ((await digest(file).catch(() => null)) !== hash) {
        valid = false;
        break;
      }
    if (valid) return structuredClone(previous.result);
  }
  const result = await renderFresh(input, outputDir, { timeoutMs, pages });
  const files = new Map();
  for (const file of [result.pdf, ...result.pages]) files.set(file, await digest(file));
  if (key === JSON.stringify([resolve(input), resolve(outputDir), pages, await digest(input)]))
    lastPreview = { key, files, result: structuredClone(result) };
  return result;
}
/** Render PDF and ordered PNG pages entirely with the bundled engine. */
async function renderFresh(input, outputDir, { timeoutMs, pages }) {
  const runDir = join(resolve(outputDir), `render-${crypto.randomUUID()}`);
  await mkdir(runDir, { recursive: true });
  const pdf = join(runDir, basename(input, extname(input)) + ".pdf");
  const result = await kitOperation("render", input, pdf, timeoutMs, join(runDir, "pages"), pages);
  if (!(await stat(pdf)).size || !result.pages?.length)
    throw new Error("Bundled renderer produced no PDF or page images");
  for (const page of result.pages)
    if (!(await stat(page)).size) throw new Error("Bundled renderer produced an empty page image");
  return {
    ...result,
    pdf,
    note: "Inspect every returned page image; render success alone is not a visual quality check.",
  };
}

/** Convert a saved Office file to a distinct fresh output extension. */
export async function convertOffice(input, output, { timeoutMs = 120000 } = {}) {
  await mkdir(dirname(resolve(output)), { recursive: true });
  return { ...(await kitOperation("convert", input, output, timeoutMs)), path: resolve(output) };
}
