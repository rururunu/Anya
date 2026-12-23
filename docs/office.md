# Office document workflows

Office processing uses saved files, on-demand skills and versioned Office and Deno runtimes. Save live changes or attach a saved copy before processing.

## Available workflows

- `load_skill documents`: Word creation, targeted OOXML editing, readable styles/tables and page validation.
- `load_skill spreadsheets`: Excel analysis, addressed data/formulas, batch editing and calculation checks.
- `load_skill presentations`: editable PPT creation, targeted existing-deck edits and slide validation.
- `read_office_file`: structured saved-file reading with `path`, `sheet`, `slide`, 1-based `offset` and `limit` (maximum 500 records). `read_file` also routes Office files through this reader; its Office offset counts records, not text lines.
- `prepare_office_runtime`: exact executable, import URL, CLI and API paths. Loading an Office skill prepares these automatically.

These three Office skills are available while the engine is on. You can turn it off under **Settings → Components**. `generate_word` and `docx` remain compatibility shortcuts to `documents`.

## Execution and packaging

Since desktop version 0.3.2, the MSI carries a catalog of the required component versions. On first use, Anya reuses matching installed components or verifies files preserved from an older installation. When it needs a missing version, it downloads the corresponding Office or Deno archive and checks it against the catalog. For offline work, open **Settings → Components → Download now** while connected and wait until installation completes. Both components then work offline and are reused by later app versions that request the same content.

The Office component contains docx, ExcelJS, PptxGenJS, JSZip, fast-xml-parser, LibreOffice Kit and its private Node runtime. `pnpm build:office-runtime` prepares the libraries, engine and third-party notices in `src-tauri/resources/office/`. The desktop build packages Office and Deno as separate ZIPs. The app places the script entry points and API guide in `{app-local-data}/runtimes/office/v1/` and uses the engine from the installed component. The components provide the dependencies needed to run these scripts. [Desktop release packaging](./release.md)

The agent writes a reusable JavaScript task script, runs it using the returned Deno path and the existing shell lifecycle, validates the output package, reads back content and renders previews for inspection. Long commands use background jobs and actual exit polling. Script sources and outputs remain available for task recovery; application-restart continuation is not implied.

## Validation boundaries

- `validateOffice` checks ZIP CRC, XML syntax and required package parts. It does not prove complete OOXML schema compliance, relationship correctness or visual layout.
- `renderOffice` uses bundled LibreOffice Kit without system LibreOffice or Poppler. It uses fresh output directories and process timeouts, returning PDF and ordered PNG paths. The agent must inspect images; successful rendering alone is not visual verification.
- `recalculateWorkbook` uses bundled LibreOffice Kit to calculate a fresh `.xlsx` copy. Verify affected results and representative input changes. Excel-specific formulas/features may differ; ExcelJS itself does not calculate formulas, and setting `fullCalcOnLoad` is not calculation evidence.
- If a renderer/calculation dependency is unavailable, report the unverified scope explicitly. Do not claim that layout or formula results were checked.
- Body/slide text reading does not capture every image, header, comment, revision, note or animation. Inspect additional OOXML parts or previews when these matter.
- Preserve complex templates and unsupported objects through targeted package edits. ExcelJS must not silently rewrite VBA `.xlsm` or unsupported workbook features; PptxGenJS does not provide full-fidelity import of existing decks.
- Convert legacy `.doc`, `.xls` and `.ppt` copies with `convertOffice` using the bundled engine. Renaming an extension is not conversion.

Windows native rendering uses system fonts and requires the Microsoft VC++ v14 runtime. Missing fonts are reported in results. Engine failures are reported without switching to a system renderer.

## Checks

Run `pnpm build:office-runtime` followed by `pnpm test:office-runtime` for real DOCX/XLSX/PPTX round trips and offline bundled-Deno smoke checks. The Office eval fixtures (`--include-office --filter office`) exercise skill loading without requiring Microsoft Office.

## Delivering generated files

After generation and the required validation, call `present` for final DOCX/XLSX/PPTX, PDF or image files. Editable sources and reading copies can be delivered together. Deliver scripts and intermediates only when needed by the user. Conversion and rendering do not automatically create cards, and successful `present` does not establish layout or formula correctness. See [file delivery cards](./file-delivery.md).

Use read_office_file with windows for multiple slices of a single saved document. A batch accepts 1–64 windows and shares a single in-memory snapshot. Use node scripts/office/benchmark.mjs for local read and validation timings. Set ANYA_BENCH_ROWS to change the row count and ANYA_OFFICE_TIMING=1 to log desktop Office process times.
