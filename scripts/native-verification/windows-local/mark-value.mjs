// Marks checklist rows done in a CSV, touching only those lines.
// Usage: node mark-value.mjs <csv> <key column> <ids comma separated> <evidence link markdown> <columns comma separated> [evidence column] [value, default DONE]
// Each named column is set to the value; the evidence link is appended to the evidence column with " · ".
import fs from "node:fs";

const [file, keyColumn, idList, link, columnList, evidenceColumn = "native_evidence", value = "DONE"] = process.argv.slice(2);
const ids = new Set(idList.split(",").filter(Boolean));
const columns = columnList.split(",").filter(Boolean);

function parseLine(line) {
  const out = []; let field = "", quoted = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quoted) {
      if (c === '"') { if (line[i + 1] === '"') { field += '"'; i++; } else quoted = false; }
      else field += c;
    } else if (c === '"') quoted = true;
    else if (c === ",") { out.push(field); field = ""; }
    else field += c;
  }
  out.push(field);
  return out;
}
const quote = (v) => (/[",\r\n]/.test(v) ? `"${v.replaceAll('"', '""')}"` : v);
const serialize = (fields) => fields.map(quote).join(",");

const raw = fs.readFileSync(file, "utf8");
const bom = raw.startsWith("﻿") ? "﻿" : "";
const eol = raw.includes("\r\n") ? "\r\n" : "\n";
const lines = raw.slice(bom.length).split(eol);
const header = parseLine(lines[0]);
const key = header.indexOf(keyColumn);
const evidence = header.indexOf(evidenceColumn);
const targets = columns.map((c) => header.indexOf(c));
if (key < 0 || evidence < 0 || targets.some((t) => t < 0)) throw new Error("unknown column");
const changed = [];
for (let n = 1; n < lines.length; n++) {
  if (!lines[n]) continue;
  const fields = parseLine(lines[n]);
  if (!ids.has(fields[key])) continue;
  if (fields.length !== header.length) throw new Error(`row ${n + 1} has ${fields.length} fields`);
  if (serialize(fields) !== lines[n]) throw new Error(`row ${fields[key]} does not round-trip; not editing`);
  for (const t of targets) fields[t] = value;
  if (!fields[evidence].includes(link)) fields[evidence] = fields[evidence] ? `${fields[evidence]} · ${link}` : link;
  lines[n] = serialize(fields);
  changed.push(fields[key]);
}
fs.writeFileSync(file, bom + lines.join(eol));
const missing = [...ids].filter((id) => !changed.includes(id));
console.log(`changed=${changed.join(",")}${missing.length ? ` missing=${missing.join(",")}` : ""}`);
