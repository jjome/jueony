// Node port of scripts/render_native_rust_progress.py for a machine without Python.
// Usage: node render-progress.mjs <docs dir> [--check]
import fs from "node:fs";
import path from "node:path";

const DOCS = path.resolve(process.argv[2]);
const CHECK = process.argv.includes("--check");
const OUTPUT = path.join(DOCS, "native-rust-progress.md");
const WORK_DETAILS = path.join(DOCS, "native-rust-work");
const AXES = ["implementation", "verification", "agent"];
const LABELS = {
  implementation: { PLANNED: "☐ 계획", PARTIAL: "◐ 진행", DONE: "☑ 완료" },
  verification: { NOT_RUN: "☐ 미검증", PARTIAL: "◐ 부분", DONE: "☑ 완료" },
  agent: { NA: "—", PLANNED: "☐ 미연결", PARTIAL: "◐ 부분", CONNECTED: "☑ 연결" },
};
const COMPLETE = { implementation: "DONE", verification: "DONE", agent: "CONNECTED" };

function parseCsv(text) {
  if (text.charCodeAt(0) === 0xfeff) text = text.slice(1);
  const rows = [];
  let row = [], field = "", quoted = false, i = 0;
  while (i < text.length) {
    const c = text[i];
    if (quoted) {
      if (c === '"') {
        if (text[i + 1] === '"') { field += '"'; i += 2; continue; }
        quoted = false; i++; continue;
      }
      field += c; i++; continue;
    }
    if (c === '"') { quoted = true; i++; continue; }
    if (c === ",") { row.push(field); field = ""; i++; continue; }
    if (c === "\r" && text[i + 1] === "\n") { i++; continue; }
    if (c === "\n") { row.push(field); rows.push(row); row = []; field = ""; i++; continue; }
    field += c; i++;
  }
  if (field !== "" || row.length) { row.push(field); rows.push(row); }
  return rows;
}

function readRows(name, key) {
  const [header, ...body] = parseCsv(fs.readFileSync(path.join(DOCS, name), "utf8"));
  const rows = new Map();
  body.forEach((values, index) => {
    if (values.length !== header.length) throw new Error(`${name}: invalid row ${index + 2}`);
    const row = Object.fromEntries(header.map((h, k) => [h, values[k]]));
    const id = row[key];
    if (!id || rows.has(id)) throw new Error(`${name}: invalid or duplicate row ${index + 2}`);
    rows.set(id, row);
  });
  return rows;
}

function readPlan() {
  const phases = new Map();
  let phase = null;
  const seen = new Set();
  for (const line of fs.readFileSync(path.join(DOCS, "149-native-rust-work-plan.md"), "utf8").replace(/^\uFEFF/, "").split(/\r?\n/)) {
    const heading = line.match(/^## (\d+단계 · .+)$/);
    if (heading) { phase = heading[1]; phases.set(phase, new Map()); }
    const match = line.match(/^\| (NR-\d+) \| ([^|]+) \|/);
    if (match) {
      const [, id, deps] = match;
      if (phase === null || seen.has(id)) throw new Error(`Unexpected plan work ID ${id}`);
      seen.add(id);
      const prereq = [];
      for (const expr of deps.match(/NR-\d+(?:~NR-\d+)?/g) || []) {
        const [start, end] = expr.split("~");
        if (end) {
          for (let n = parseInt(start.slice(3), 10); n <= parseInt(end.slice(3), 10); n++) prereq.push(`NR-${String(n).padStart(2, "0")}`);
        } else prereq.push(start);
      }
      phases.get(phase).set(id, prereq);
    }
  }
  return phases;
}

const stateLabels = (row, prefix = "") => AXES.map((axis) => LABELS[axis][row[prefix + axis]]);
const complete = (row, prefix = "") => AXES.every((axis) => [COMPLETE[axis], "NA"].includes(row[prefix + axis]));
function totals(rows, prefix = "") {
  return AXES.map((axis) => {
    const counts = {};
    for (const row of rows) counts[row[prefix + axis]] = (counts[row[prefix + axis]] || 0) + 1;
    const applicable = rows.length - (counts.NA || 0);
    let result = applicable ? `${counts[COMPLETE[axis]] || 0}/${applicable}` : "—";
    if (counts.PARTIAL) result += ` · 부분 ${counts.PARTIAL}`;
    return result;
  });
}
const cell = (value) => value.replaceAll("|", "\\|").replaceAll("\n", " ");
const tableRow = (...fields) => "| " + fields.map(cell).join(" | ") + " |";
const workDetailPath = (id) => path.join(WORK_DETAILS, `${id.toLowerCase()}.md`);
const workLinks = (ids) => ids.map((id) => `[${id}](${path.relative(DOCS, workDetailPath(id)).split(path.sep).join("/")})`).join(" · ") || "—";
function renderWorkDetail(id, row) {
  const lines = [`# ${id} · ${row.title}`, "", "[네이티브 체크리스트](../native-rust-progress.md#단계별-체크리스트)", ""];
  for (const field of ["note", "evidence"]) {
    if (row[field]) {
      const content = row[field].replace(/(?<=\]\()(<?)(?!(?:[a-zA-Z][\p{L}\p{N}_+.-]*:|[/#]))(?=[^<>\s)])/gu, "$1../");
      lines.push(content, "");
    }
  }
  return lines.join("\n");
}
// Executable work moved out of the current MVP. It keeps its states and evidence but leaves every MVP total.
const DEFERRED = "DEFERRED";
const KINDS = new Set(["TASK", "ROLLUP", "STATE_ROLLUP", DEFERRED]);

function taskRows(rows, statuses) {
  const lines = [];
  for (const row of [...rows].sort((a, b) => cmp(a.native_work, b.native_work) || cmp(a.legacy_id, b.legacy_id))) {
    const id = row.legacy_id;
    const owner = row.native_work;
    const followups = row.native_followup.split(/\s+/).filter(Boolean);
    if (!statuses.has(owner) || followups.some((item) => !statuses.has(item))) throw new Error(`Unknown work ID for ${id}`);
    const source = `[${id}](<${row.legacy_source}>) ${row.legacy_task}`;
    lines.push(tableRow(source, workLinks([owner, ...followups]), ...stateLabels(row, "native_"), row.native_evidence || "—"));
  }
  return lines;
}

function headingLink(title) {
  const anchor = title.toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, "").replaceAll(" ", "-");
  return `[${title}](#${anchor})`;
}
const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

function render() {
  const phases = readPlan();
  const planIds = [...phases.values()].flatMap((phase) => [...phase.keys()]);
  const statuses = readRows("native-rust-work-status.csv", "work_id");
  const migration = readRows("native-rust-migration.csv", "legacy_id");
  const groups = JSON.parse(fs.readFileSync(path.join(DOCS, "features/index.json"), "utf8").replace(/^\uFEFF/, "")).groups;
  const featureIds = groups.flatMap((group) => group.ids);
  if (planIds.length !== statuses.size || planIds.some((id) => !statuses.has(id))) throw new Error("Work status IDs do not match the implementation plan");
  if (featureIds.length !== migration.size || featureIds.some((id) => !migration.has(id))) throw new Error("Migration IDs do not match the feature index");
  if ([...migration.values()].some((row) => !KINDS.has(row.kind))) throw new Error("Unknown migration kind");
  const tasks = [...migration.values()].filter((row) => row.kind === "TASK");
  const deferred = [...migration.values()].filter((row) => row.kind === DEFERRED);
  const taskTotals = totals(tasks, "native_");
  const implCounts = {};
  for (const row of tasks) implCounts[row.native_implementation] = (implCounts[row.native_implementation] || 0) + 1;
  const implDone = implCounts.DONE || 0;
  const taskCount = tasks.length;
  const rate = taskCount ? `${((implDone / taskCount) * 100).toFixed(1)}%` : "—";
  const ready = [];
  for (const phase of phases.values()) {
    for (const [id, deps] of phase) {
      if (!complete(statuses.get(id)) && deps.every((dep) => complete(statuses.get(dep)))) ready.push(id);
    }
  }
  const lines = [
    "# Jueony 네이티브 체크리스트", "",
    "[설계](148-native-rust-architecture.md) · [구현 계획과 완료 기준](149-native-rust-work-plan.md) · [사용자 동작별 완료 기록](149-native-rust-work-plan.md#사용자-동작별-완료-기록) · [기존 편집기 현황](jueony-progress.md)", "",
    `**전체 구현 완료율 ${rate}** · 기능별 실행 작업 완료 ${implDone}/${taskCount}`, "",
    `**남은 구현 ${taskCount - implDone}개** · 부분 구현 ${implCounts.PARTIAL || 0} · 착수 전 ${implCounts.PLANNED || 0}`, "",
    `검증 ${taskTotals[1]} · Agent ${taskTotals[2]}`, "",
    ...(deferred.length ? [`MVP에서 뺀 추후 개발 ${deferred.length}개는 위 분모에 넣지 않는다. [추후 개발](#추후-개발)`, ""] : []),
    `**다음 착수 가능** ${workLinks(ready)}`, "",
    "## 단계별 요약", "",
    "| 단계 | 작업 | 구현 | 검증 | Agent |", "| --- | ---: | ---: | ---: | ---: |",
  ];
  for (const [phase, entries] of phases) {
    const rows = [...entries.keys()].map((id) => statuses.get(id));
    lines.push(tableRow(headingLink(phase), String(rows.length), ...totals(rows)));
  }
  lines.push(
    tableRow("**전체 작업**", String(statuses.size), ...totals([...statuses.values()])), "",
    "## 기능별 요약", "",
    "| 기능 | 상위 범위 | 구현 | 검증 | Agent | 첫 미완료 담당 |",
    "| --- | ---: | ---: | ---: | ---: | --- |",
  );
  const detail = [];
  for (const group of groups) {
    const rows = group.ids.map((id) => migration.get(id));
    if (rows.some((row) => row.feature !== group.key)) throw new Error(`Incorrect feature assignment for ${group.key}`);
    const active = rows.filter((row) => row.kind === "TASK");
    const title = group.title;
    const firstPending = [...new Set(active.filter((row) => !complete(row, "native_")).map((row) => row.native_work))].sort(cmp).slice(0, 1);
    const rollups = rows.filter((row) => row.kind !== "TASK" && row.kind !== DEFERRED);
    lines.push(tableRow(headingLink(title), String(rollups.length), ...totals(active, "native_"), workLinks(firstPending)));
    detail.push(`### ${title}`, "", `실행 작업 ${active.length}개`, "",
      "| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |",
      "| --- | --- | --- | --- | --- | --- |");
    detail.push(...taskRows(active, statuses));
    detail.push("");
  }
  lines.push("", `상위 범위 ${migration.size - tasks.length - deferred.length}개는 기능 범위의 크기를 보여준다. 구현·검증·Agent 분모에는 실행 작업만 포함한다.`, "",
    "## 단계별 체크리스트", "");
  for (const [phase, entries] of phases) {
    const showResults = [...entries.keys()].some((id) => statuses.get(id).result_summary);
    const headings = ["작업", "선행", "구현", "검증", "Agent"];
    if (showResults) headings.push("확인 결과");
    lines.push(`### ${phase}`, "", tableRow(...headings), tableRow(...headings.map(() => "---")));
    for (const [id, deps] of entries) {
      const row = statuses.get(id);
      const cells = [`${workLinks([id])} ${row.title}`, workLinks(deps), ...stateLabels(row)];
      if (showResults) cells.push(row.result_summary || "—");
      lines.push(tableRow(...cells));
    }
    lines.push("");
  }
  lines.push("## 기능별 세부 체크리스트", "",
    "기능별 표에서 기존 기능 ID와 네이티브 담당 작업을 확인할 수 있다.", "",
    ...detail);
  if (deferred.length) {
    lines.push("## 추후 개발", "",
      `MVP에서 빼 다음 개발로 넘긴 작업 ${deferred.length}개다. 상태와 근거는 그대로 두고 진행률·남은 구현·검증 분모에서는 뺀다.`, "",
      "| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |",
      "| --- | --- | --- | --- | --- | --- |",
      ...taskRows(deferred, statuses), "");
  }
  lines.push("## 상태 갱신", "",
    `${statuses.size}개 작업의 상태와 NR별 상세 문서는 [작업 상태 CSV](native-rust-work-status.csv)에서 갱신한다. 기능별 상태와 근거는 [이관표 CSV](native-rust-migration.csv)에서 갱신한다. 다음 착수 가능 표시는 선행 작업의 상태를 기준으로 계산한다.`, "",
    "```text", "python scripts/render_native_rust_progress.py", "python scripts/render_native_rust_progress.py --check", "```", "");
  const outputs = new Map(planIds.map((id) => [workDetailPath(id), renderWorkDetail(id, statuses.get(id))]));
  outputs.set(OUTPUT, lines.join("\n"));
  return outputs;
}

let stale = 0;
for (const [output, rendered] of render()) {
  const content = Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from(rendered, "utf8")]);
  if (fs.existsSync(output) && fs.readFileSync(output).toString("binary").replaceAll("\r\n", "\n") === content.toString("binary")) continue;
  stale++;
  if (CHECK) { console.log(`Stale checklist output: ${output}`); continue; }
  fs.mkdirSync(path.dirname(output), { recursive: true });
  fs.writeFileSync(output, content);
  console.log(`wrote ${output}`);
}
console.log(`stale=${stale}`);
process.exit(CHECK && stale ? 1 : 0);
