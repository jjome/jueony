# N042 허용 오차 기록 양식

[N042 비교 절차](../../docs/native-editor-hancom-print-comparison.md) · [허용 오차 파일](tolerances.json)

`Compare-HancomPrintLayout.ps1`가 `DIFF`로 분류한 차이를 결함으로 등록하지 않고 받아들일 때만 이 양식을 쓴다. 한 줄이 차이 하나다. 원인을 설명하지 못하는 차이는 허용하지 않고 결함으로 등록한다. `BLOCKED`(생산자 미확인, 글꼴 불일치, 위치 미측정)와 `FAIL`은 허용 오차로 넘길 수 없다.

## 비교 실행 정보

| 항목 | 값 |
| --- | --- |
| `comparison.json` SHA-256 | |
| `engineFingerprintId` | |
| 패키지 매니페스트 SHA-256 | |
| 한글 판본 (`hancom.version`) | |
| 한글 실행 파일 SHA-256 | |
| 비교 원본 (`-Source`) | `SavePdf` / `PrintPdf` |
| 프린터와 드라이버 (`PrintPdf`일 때) | |
| 글꼴 지문 (`fonts.hancomPc`의 이름·파일 SHA-256) | |
| 사용한 `tolerances.json` SHA-256 | |
| 기록자·일자 | |

## 받아들인 차이

| 사례 | 형식 | 결함 종류 | 쪽 | 측정값 | 현재 허용값 | 제안 허용값 | 원인 분석 | 근거 파일과 SHA-256 | 승인자 | 승인일 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | | | | | | | | | | |

- 결함 종류는 `PAGE_COUNT`, `PAPER_SIZE`, `TEXT_CONTENT`, `TEXT_REFLOW`, `PAGE_BREAK_SHIFT`, `OBJECT_POSITION`, `MARKER_MISSING`, `RASTER_DIFF` 중 하나다.
- 측정값과 현재 허용값은 `comparison.json`의 `differences[].measured`, `differences[].tolerance`를 그대로 옮긴다.
- 원인 분석에는 두 PDF의 해당 쪽을 같은 배율로 렌더링해 비교한 결과, 글꼴·조판 규칙 중 어느 쪽 차이인지, 사용자에게 보이는 영향을 적는다.
- 근거 파일은 비교 폴더의 `work/<사례>-<형식>/` 아래 bbox HTML이나 PNG처럼 판단에 쓴 파일이다.

## tolerances.json으로 옮기기

승인한 줄마다 `overrides`에 항목 하나를 추가한다. `key`는 `paperSizePt`, `markerPositionPt`, `lineCountDelta`, `lineBoundaryDelta`, `pageCountDelta`, `pageBreakShiftChars`, `rasterDiffRatio` 중 하나다. 승인 기록 네 칸이 모두 있어야 스크립트가 받아들인다.

```json
{
  "caseId": "body-table-header",
  "format": "hwpx",
  "key": "markerPositionPt",
  "value": 1.0,
  "approval": {
    "approvedBy": "검수 책임자 이름",
    "approvedOn": "2026-12-15",
    "reason": "한글 2024가 표 셀 안쪽 여백을 0.7pt 크게 잡는다. 표 테두리와 본문 위치는 같다.",
    "evidence": "comparison.json sha256=<값>, work/body-table-header-hwpx/raster/jueony-p2.png"
  }
}
```

모든 사례에 같은 값을 쓰려면 `defaults`를 바꾸고 `defaultsApproval`에 같은 형식의 승인 기록을 넣는다. 서로 다른 글꼴을 같은 것으로 보려면 `approvedFontSubstitutions`에 `{ "jueony": "글꼴", "hancom": "글꼴", "caseId": null, "approval": { ... } }`를 추가한다. 이 경우에도 위치 비교는 계속 실행된다.

바꾼 `tolerances.json`으로 비교를 새 출력 폴더에 다시 실행하고, 새 `comparison.json` SHA-256을 이 기록에 덧붙인다.
