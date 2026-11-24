"""Prepare and optionally run the offline N036 synthetic retrieval experiment."""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from time import perf_counter

COSINE_FLOOR = 0.80
RRF_K = 60
LIMIT = 64
SCOPES = {"holdout", "workspace-service/false", "workspace-service/true", "workspace-other/false"}


def read_export(log):
    groups = {}
    cases = defaultdict(list)
    identifiers = set()
    for line in log.read_text(encoding="utf-8-sig").splitlines():
        match = re.search(r"(?:^| \.\.\. )N036 (\{.*\})$", line)
        if not match:
            continue
        row = json.loads(match[1])
        scope = row["scope"]
        if scope not in SCOPES:
            raise ValueError(f"Unexpected scope {scope}")
        if "passages" in row:
            if scope in groups:
                raise ValueError(f"Duplicate scope {scope}")
            groups[scope] = row["passages"]
        else:
            if row["id"] in identifiers:
                raise ValueError(f"Duplicate case {row['id']}")
            identifiers.add(row["id"])
            cases[scope].append(row)
    if groups.keys() != SCOPES or cases.keys() != SCOPES or len(identifiers) != 28:
        raise ValueError("Expected the 22 fixed questions and six holdout questions across four scopes")
    for scope, passages in groups.items():
        docs = {item["doc"] for item in passages}
        for case in cases[scope]:
            ids = case["bm25"]
            if (len(ids) > LIMIT or len(set(ids)) != len(ids)
                    or any(not isinstance(i, int) or i < 0 or i >= len(passages) for i in ids)
                    or not set(case["expected_docs"]).issubset(docs)):
                raise ValueError(f"Invalid selected passage scope: {case['id']}")
    return groups, cases


def input_for(passages, cases):
    inputs = {str(i): row["text"] for i, row in enumerate(passages)}
    return {
        "passages": inputs,
        "queries": [{"id": case["id"], "text": case["query"], "allowed": list(inputs)} for case in cases],
    }


def fuse(dense, lexical):
    lexical_ranks = {i: rank for rank, i in enumerate(lexical, 1)}
    scored = [
        (1 / (RRF_K + rank) + 1 / (RRF_K + lexical_ranks[i]), i)
        for rank, i in enumerate(dense, 1) if i in lexical_ranks
    ]
    return [i for _, i in sorted(scored, key=lambda entry: (-entry[0], entry[1]))]


def score(case, ids, passages):
    expected = case["expected_docs"]
    rows = [passages[i] for i in ids]
    return {
        "answerable": bool(expected),
        "top1": bool(rows) and rows[0]["doc"] in expected,
        "evidence": bool(expected) and all(any(
            row["doc"] in expected and term in row["text"] for row in rows
        ) for term in case["evidence"]),
        "latest": case["latest"],
        "false_positive": not expected and bool(rows),
    }


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("export_log", type=Path)
    cli.add_argument("output", type=Path, help="new isolated directory")
    cli.add_argument("--assets", type=Path, help="run inference with this existing local model directory")
    args = cli.parse_args()
    groups, cases = read_export(args.export_log)
    args.output.mkdir(parents=True, exist_ok=False)
    results = {"cosine_floor": COSINE_FLOOR, "rrf_k": RRF_K, "scopes": {}}
    summaries = defaultdict(lambda: defaultdict(int))
    runner = Path(__file__).with_name("evaluate-rag-embeddings.py")
    for scope in sorted(groups):
        passages = groups[scope]
        inputs = input_for(passages, cases[scope])
        payload = json.dumps(inputs, ensure_ascii=False).encode("utf-8")
        stem = scope.replace("/", "-")
        (args.output / f"{stem}.input.json").write_bytes(payload)
        receipt = {"input_sha256": hashlib.sha256(payload).hexdigest(),
                   "passages": len(passages), "queries": len(cases[scope])}
        results["scopes"][scope] = receipt
        if args.assets is None:
            continue
        call = subprocess.run(
            [sys.executable, "-B", str(runner), str(args.assets.resolve())],
            input=payload, capture_output=True, check=True,
        )
        raw = json.loads(call.stdout)
        (args.output / f"{stem}.inference.json").write_bytes(call.stdout)
        receipt["index_ms"] = raw["indexMilliseconds"]
        receipt["load_ms"] = raw["loadMilliseconds"]
        receipt["peak_working_bytes"] = raw["peakWorkingSetBytes"]
        receipt["queries_ms"] = sum(row["milliseconds"] for row in raw["queries"])
        receipt["fusion_ms"] = 0
        for case, answer in zip(cases[scope], raw["queries"], strict=True):
            if case["id"] != answer["id"]:
                raise ValueError("Inference query order changed")
            dense = [int(i) for i, similarity in answer["scores"] if similarity >= COSINE_FLOOR][:LIMIT]
            if len(set(dense)) != len(dense) or any(i < 0 or i >= len(passages) for i in dense):
                raise ValueError("Inference returned an out-of-scope passage")
            start = perf_counter()
            hybrid = fuse(dense, case["bm25"])
            receipt["fusion_ms"] += (perf_counter() - start) * 1000
            dataset = "holdout" if scope == "holdout" else "fixed"
            for name, ids in [("bm25", case["bm25"]), ("embedding", dense), ("hybrid", hybrid)]:
                row = score(case, ids, passages)
                summary = summaries[f"{dataset}/{name}"]
                summary["questions"] += 1
                for key in row:
                    summary[key] += int(row[key])
                summary["latest_top1"] += int(row["latest"] and row["top1"])
    results["summaries"] = summaries
    (args.output / "summary.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
