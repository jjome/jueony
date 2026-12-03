"""Render the native progress checklist from the plan and reviewed CSV states."""

import argparse
import csv
import json
import re
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory


DOCS = Path(__file__).resolve().parents[1] / "docs"
OUTPUT = DOCS / "native-rust-progress.md"
WORK_DETAILS = DOCS / "native-rust-work"
AXES = ("implementation", "verification", "agent")
LABELS = {
    "implementation": {"PLANNED": "☐ 계획", "PARTIAL": "◐ 진행", "DONE": "☑ 완료"},
    "verification": {"NOT_RUN": "☐ 미검증", "PARTIAL": "◐ 부분", "DONE": "☑ 완료"},
    "agent": {"NA": "—", "PLANNED": "☐ 미연결", "PARTIAL": "◐ 부분", "CONNECTED": "☑ 연결"},
}
COMPLETE = dict(implementation="DONE", verification="DONE", agent="CONNECTED")
# Executable work moved out of the current MVP. It keeps its states and evidence but leaves every MVP total.
DEFERRED = "DEFERRED"
KINDS = {"TASK", "ROLLUP", "STATE_ROLLUP", DEFERRED}


def read_rows(name, key):
    with (DOCS / name).open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        rows = {}
        for row in reader:
            identifier = row.get(key)
            if not identifier or identifier in rows or None in row or None in row.values():
                raise ValueError(f"{name}: invalid or duplicate row on line {reader.line_num}")
            rows[identifier] = row
        return rows


def read_plan():
    phases = {}
    phase = None
    seen = set()
    for line in (DOCS / "149-native-rust-work-plan.md").read_text(encoding="utf-8").splitlines():
        heading = re.fullmatch(r"## (\d+단계 · .+)", line)
        if heading:
            phase = heading[1]
            phases[phase] = {}
        match = re.match(r"^\| (NR-\d+) \| ([^|]+) \|", line)
        if match:
            identifier, dependencies = match.groups()
            if phase is None or identifier in seen:
                raise ValueError(f"Unexpected plan work ID {identifier}")
            seen.add(identifier)
            prerequisite_ids = []
            for expression in re.findall(r"NR-\d+(?:~NR-\d+)?", dependencies):
                start, separator, end = expression.partition("~")
                if separator:
                    prerequisite_ids.extend(f"NR-{i:02}" for i in range(int(start[3:]), int(end[3:]) + 1))
                else:
                    prerequisite_ids.append(start)
            phases[phase][identifier] = prerequisite_ids
    return phases


def state_labels(row, prefix=""):
    return [LABELS[axis][row[prefix + axis]] for axis in AXES]


def complete(row, prefix=""):
    return all(row[prefix + axis] in (COMPLETE[axis], "NA") for axis in AXES)


def totals(rows, prefix=""):
    results = []
    for axis in AXES:
        counts = Counter(row[prefix + axis] for row in rows)
        applicable = counts.total() - counts["NA"]
        result = f"{counts[COMPLETE[axis]]}/{applicable}" if applicable else "—"
        if counts["PARTIAL"]:
            result += f" · 부분 {counts['PARTIAL']}"
        results.append(result)
    return results


def cell(value):
    return value.replace("|", r"\|").replace("\n", " ")


def table_row(*fields):
    return "| " + " | ".join(cell(field) for field in fields) + " |"


def work_detail_path(identifier):
    return WORK_DETAILS / f"{identifier.lower()}.md"


def work_links(ids):
    return " · ".join(
        f"[{identifier}]({work_detail_path(identifier).relative_to(DOCS).as_posix()})"
        for identifier in ids
    ) or "—"


def render_work_detail(identifier, row):
    lines = [f"# {identifier} · {row['title']}", "",
             "[네이티브 체크리스트](../native-rust-progress.md#단계별-체크리스트)", ""]
    for field in ("note", "evidence"):
        if row[field]:
            # The status CSV stores Markdown paths relative to docs/.
            content = re.sub(r"(?<=\]\()(?P<angle><?)(?!(?:[a-zA-Z][\w+.-]*:|[/#]))(?=[^<>\s)])",
                             r"\g<angle>../", row[field])
            lines.extend([content, ""])
    return "\n".join(lines)


def task_rows(rows, statuses):
    lines = []
    for row in sorted(rows, key=lambda item: (item["native_work"], item["legacy_id"])):
        identifier = row["legacy_id"]
        owner = row["native_work"]
        followups = row["native_followup"].split()
        if owner not in statuses or any(item not in statuses for item in followups):
            raise ValueError(f"Unknown work ID for {identifier}")
        source = f"[{identifier}](<{row['legacy_source']}>) {row['legacy_task']}"
        lines.append(table_row(source, work_links([owner, *followups]), *state_labels(row, "native_"),
                               row["native_evidence"] or "—"))
    return lines


def heading_link(title):
    anchor = re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
    return f"[{title}](#{anchor})"


def render():
    phases = read_plan()
    plan_ids = [identifier for phase in phases.values() for identifier in phase]
    statuses = read_rows("native-rust-work-status.csv", "work_id")
    migration = read_rows("native-rust-migration.csv", "legacy_id")
    groups = json.loads((DOCS / "features/index.json").read_text(encoding="utf-8"))["groups"]
    feature_ids = [identifier for group in groups for identifier in group["ids"]]
    if len(plan_ids) != len(statuses) or set(plan_ids) != statuses.keys():
        raise ValueError("Work status IDs do not match the implementation plan")
    if len(feature_ids) != len(migration) or set(feature_ids) != migration.keys():
        raise ValueError("Migration IDs do not match the feature index")
    if any(row["kind"] not in KINDS for row in migration.values()):
        raise ValueError("Unknown migration kind")
    tasks = [row for row in migration.values() if row["kind"] == "TASK"]
    deferred = [row for row in migration.values() if row["kind"] == DEFERRED]
    task_totals = totals(tasks, "native_")
    implementation_counts = Counter(row["native_implementation"] for row in tasks)
    implementation_done = implementation_counts[COMPLETE["implementation"]]
    task_count = len(tasks)
    implementation_rate = f"{implementation_done / task_count:.1%}" if task_count else "—"
    ready = []
    for phase in phases.values():
        for identifier, dependencies in phase.items():
            if not complete(statuses[identifier]) and all(complete(statuses[dep]) for dep in dependencies):
                ready.append(identifier)

    lines = [
        "# Jueony 네이티브 체크리스트", "",
        "[설계](148-native-rust-architecture.md) · [구현 계획과 완료 기준](149-native-rust-work-plan.md) · [사용자 동작별 완료 기록](149-native-rust-work-plan.md#사용자-동작별-완료-기록) · [기존 편집기 현황](jueony-progress.md)", "",
        f"**전체 구현 완료율 {implementation_rate}** · 기능별 실행 작업 완료 {implementation_done}/{task_count}", "",
        f"**남은 구현 {task_count - implementation_done}개** · 부분 구현 {implementation_counts['PARTIAL']} · 착수 전 {implementation_counts['PLANNED']}", "",
        f"검증 {task_totals[1]} · Agent {task_totals[2]}", "",
        *([f"MVP에서 뺀 추후 개발 {len(deferred)}개는 위 분모에 넣지 않는다. [추후 개발](#추후-개발)", ""] if deferred else []),
        f"**다음 착수 가능** {work_links(ready)}", "",
        "## 단계별 요약", "",
        "| 단계 | 작업 | 구현 | 검증 | Agent |", "| --- | ---: | ---: | ---: | ---: |",
    ]
    for phase, entries in phases.items():
        rows = [statuses[identifier] for identifier in entries]
        lines.append(table_row(heading_link(phase), str(len(rows)), *totals(rows)))
    lines.extend([
        table_row("**전체 작업**", str(len(statuses)), *totals(list(statuses.values()))), "",
        "## 기능별 요약", "",
        "| 기능 | 상위 범위 | 구현 | 검증 | Agent | 첫 미완료 담당 |",
        "| --- | ---: | ---: | ---: | ---: | --- |",
    ])
    detail = []
    for group in groups:
        rows = [migration[identifier] for identifier in group["ids"]]
        if any(row["feature"] != group["key"] for row in rows):
            raise ValueError(f"Incorrect feature assignment for {group['key']}")
        active = [row for row in rows if row["kind"] == "TASK"]
        title = group["title"]
        first_pending = sorted({
            row["native_work"] for row in active if not complete(row, "native_")
        })[:1]
        rollups = [row for row in rows if row["kind"] not in ("TASK", DEFERRED)]
        lines.append(table_row(heading_link(title), str(len(rollups)),
                               *totals(active, "native_"), work_links(first_pending)))
        detail.extend([
            f"### {title}", "", f"실행 작업 {len(active)}개", "",
            "| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |",
            "| --- | --- | --- | --- | --- | --- |",
        ])
        detail.extend(task_rows(active, statuses))
        detail.append("")
    lines.extend([
        "", f"상위 범위 {len(migration) - len(tasks) - len(deferred)}개는 기능 범위의 크기를 보여준다. 구현·검증·Agent 분모에는 실행 작업만 포함한다.", "",
        "## 단계별 체크리스트", "",
    ])
    for phase, entries in phases.items():
        show_results = any(statuses[identifier].get("result_summary") for identifier in entries)
        headings = ["작업", "선행", "구현", "검증", "Agent"]
        if show_results:
            headings.append("확인 결과")
        lines.extend([
            f"### {phase}", "",
            table_row(*headings),
            table_row(*(["---"] * len(headings))),
        ])
        for identifier, dependencies in entries.items():
            row = statuses[identifier]
            cells = [f"{work_links([identifier])} {row['title']}",
                     work_links(dependencies), *state_labels(row)]
            if show_results:
                cells.append(row.get("result_summary") or "—")
            lines.append(table_row(*cells))
        lines.append("")
    lines.extend([
        "## 기능별 세부 체크리스트", "",
        "기능별 표에서 기존 기능 ID와 네이티브 담당 작업을 확인할 수 있다.", "",
        *detail,
    ])
    if deferred:
        lines.extend([
            "## 추후 개발", "",
            f"MVP에서 빼 다음 개발로 넘긴 작업 {len(deferred)}개다. 상태와 근거는 그대로 두고 진행률·남은 구현·검증 분모에서는 뺀다.", "",
            "| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |",
            "| --- | --- | --- | --- | --- | --- |",
            *task_rows(deferred, statuses), "",
        ])
    lines.extend([
        "## 상태 갱신", "",
        f"{len(statuses)}개 작업의 상태와 NR별 상세 문서는 [작업 상태 CSV](native-rust-work-status.csv)에서 갱신한다. 기능별 상태와 근거는 [이관표 CSV](native-rust-migration.csv)에서 갱신한다. 다음 착수 가능 표시는 선행 작업의 상태를 기준으로 계산한다.", "",
        "```text", "python scripts/render_native_rust_progress.py", "python scripts/render_native_rust_progress.py --check", "```", "",
    ])
    outputs = {
        work_detail_path(identifier): render_work_detail(identifier, statuses[identifier])
        for identifier in plan_ids
    }
    outputs[OUTPUT] = "\n".join(lines)
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    # Windows PowerShell 5.1 uses the system code page for text without a BOM.
    for output, rendered in render().items():
        content = rendered.encode("utf-8-sig")
        if output.is_file() and output.read_bytes().replace(b"\r\n", b"\n") == content:
            continue
        if args.check:
            parser.exit(1, f"Stale checklist output: {output}\n")
        output.parent.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(dir=output.parent) as directory:
            staged = Path(directory) / output.name
            staged.write_bytes(content)
            staged.replace(output)


if __name__ == "__main__":
    main()
