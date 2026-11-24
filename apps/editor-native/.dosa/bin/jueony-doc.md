# HWP·HWPX 검사 및 PDF 명령줄 도구

이 문서는 [Windows 명령줄 도구](../../src/bin/jueony-doc.rs)에 대응한다. 편집기와 같은 문서 파사드로 HWP·HWPX를 열어 구조와 쪽 배치를 확인하거나 새 PDF를 만든다. [편집기 파사드](../jueony.md) · [쪽 배치 검사](../layout_audit.md) · [PDF 새 파일 저장](../adapters/pdf_file.md)

## 자기 계약과 사용 계약

```text
jueony-doc inspect <source.hwp|source.hwpx> [page|first-last]
jueony-doc audit <source.hwp|source.hwpx> <page|first-last>
jueony-doc export-pdf <source.hwp|source.hwpx> <new-target.pdf> [page|first-last]
jueony-doc convert <source.hwp|source.hwpx> <new-target.hwp|new-target.hwpx>
jueony-doc --help
```

`convert`는 대상 확장자로 저장 형식을 선택하고 새 파일 저장 계약을 사용한다. 원본 파일은 읽기만 한다. 대상이 이미 있거나 엔진이 저장을 거절하면 실패를 반환한다. 성공 JSON은 `source_format`과 `format`을 반환한다.

- 쪽 번호는 1부터 센다. 연속 범위는 양 끝을 포함한다. 시작값 0, 역순, 문서 밖 번호 및 인수 반복은 오류다. 상대 경로는 명령을 실행한 폴더를 기준으로 해석한다.
- `inspect`는 표준 출력에 `format`과 `page_count`를 담은 JSON을 기록한다. 쪽을 지정하면 `pages`에 각 쪽 번호, DIP 너비·높이, 표와 셀 개수를 추가한다. 출력 필드는 문서 본문과 경로를 포함하지 않는다.
- `audit`는 반드시 검사할 범위를 받는다. `source_format`, `source_page_count`, `first_page`, `last_page`, `issues`, `truncated`, `overlap_scan_limited`를 JSON으로 반환한다. 명령 하나로 최대 32쪽을 검사한다.
- `export-pdf`는 선택한 쪽 또는 전체 쪽을 새 PDF에 기록한다. 결과 JSON은 원본 형식, 전체 쪽 수 및 출력 원본 범위를 보고한다. 같은 이름의 파일이 있는 경우 생성 오류를 반환하고 기존 데이터를 보존한다.
- 도움말과 성공은 종료 코드 0이다. 명령·경로 인수·쪽 범위 오류는 2이며 열기, 출력 또는 파일 기록 실패는 1이다. 진단은 표준 오류와 고정된 오류 값으로 전달한다.

`audit`의 각 관측에는 `page`, `kind`, `subject`, `bounds`가 들어간다. 쪽 번호는 1부터 시작하고 텍스트 런·셀·그림의 투영 순번과 표의 구역·문단·제어 번호 및 행·열은 0부터 시작한다. `bounds`는 쪽 좌상단 기준 DIP의 `x_dip`, `y_dip`, `width_dip`, `height_dip`다. 비유한 좌표는 각 값에 `null`로 표시한다. 같은 표의 겹침은 두 번째 셀의 순번과 행·열 및 영역을 `other_cell`에 함께 담는다.

관측 유형은 `invalid_bounds`, `outside_page`, `invalid_baseline`, `empty_font_family`, `overlapping_cell`이다. 검사 결과에는 문서 본문, 원본 경로와 그림 바이트를 포함하지 않는다. 영역과 검사 제한은 현재 조판의 표시 투영을 따른다. [쪽 배치 검사 계약](../layout_audit.md)

## 로컬 IPR

1. 명령, 형식과 범위를 검사하고 공유 파사드로 원본을 연다.
2. `inspect`는 전체 쪽 수 또는 선택한 범위의 배치를 조회한다. `audit`는 명시한 범위를 공유 검사 API에 넘기고 관측 주소와 좌표를 JSON으로 기록한다.
3. PDF 출력은 기존 생성·검증 파사드에 선택 범위와 새 경로를 넘긴다. 결과가 확인되면 원본 범위와 출력 개수를 보고한다.

Windows 검증은 실제 HWP와 HWPX를 작성해 구조와 쪽 배치, 반복 검사 JSON, 선택 및 전체 PDF 내보내기를 확인한다. Windows PDF 파서로 생성된 파일의 쪽 수를 다시 검사하고 범위 오류, 잘못된 원본과 이전 문서 버전, 재출력 거부 및 원본 바이트 보존을 확인한다. 합성 관측은 셀 주소와 그림 좌표에서 비유한 값의 JSON `null` 변환을 확인한다.

## HWP·HWPX 변환 검증

2026-11-24 · `cargo test --locked --offline --target x86_64-pc-windows-gnu --bin jueony-doc` CLI 테스트 6건 통과. 합성 두 쪽 문서를 양방향으로 변환하고 `inspect 1-2`로 다시 열었다. 두 형식에서 기존 대상과 동일 경로를 거절했고, 손상 입력을 처리할 때 기존 대상과 원본의 SHA-256이 유지됐다. 검증 자료의 병합 표 HWPX는 HWP 저장 중 엔진 오류를 반환했으며 새 대상이 생기지 않고 원본 해시가 유지됐다.

작업 트리의 `build/rhwp-wrap/task13`에 `verify-conversion.ps1`, `conversion-smoke.log`, `conversion-engine-failure.log`를 남겼다.

## 중첩·병합 셀 검사

`audit`의 기존 `issues`, `overlap_scan_limited`, `cell_overlap_scope`는 종전 투영을 유지한다. 추가 `projected_cell_issues`에는 중첩·병합 셀과 같은 표의 다른 셀 사이 겹침 및 해당 셀의 원문 글줄 경계 초과를 담는다. `projected_cell_scan_limited`는 추가 검사에서 셀, 비교 쌍, 텍스트 구간 또는 결과 상한에 걸렸는지를 나타낸다.

`table.ancestors`는 바깥 표에서 안쪽 표까지의 순서를 유지한다. 쪽 번호는 1부터 시작한다. 구역·문단·컨트롤·모델 셀·행·열 및 문자 위치는 0부터 시작한다. `row_end`, `column_end`, `text.end`는 끝을 포함하지 않는다. `text.start`와 `text.end`는 소유 셀 문단의 유니코드 스칼라 범위다. 쪽으로 분할된 셀의 글줄은 쪽 절단 경계 때문에 넘침 검사에서 제외한다. 위치 확인에는 원문 대신 범위와 DIP 경계를 반환한다.

## 명시 승인 본문 수정 사본

```text
jueony-doc replace-copy --approve <source> <new-target> <sha256> <section> <paragraph> <expected> <replacement>
```

`source`와 `new-target`은 HWP 또는 HWPX 파일 경로다. `sha256`은 승인한 원본 파일의 64자리 SHA-256이며 구역과 본문 문단 번호는 0부터 시작한다. 문단 전체가 `expected`와 일치할 때만 기존 편집 엔진으로 교체한다. 빈 교체 문자열은 지원되는 본문 문단의 텍스트를 지운다. 명시 승인, 원본 해시와 문단 내용 확인을 통과하면 확장자가 지정한 형식으로 새 파일을 저장한다. 명령은 원본이나 기존 대상을 덮어쓰지 않는다. 성공 JSON은 원본·대상 형식과 구역·문단 번호를 반환한다.

삭제할 때는 원문 전체를 `expected`에 넣고 마지막 인수로 길이 0인 문자열을 전달한다. 빈 문자열을 전달할 수 있는 셸 호출 방식을 사용한다. 이미 비어 있는 문단에 두 문자열을 모두 길이 0으로 전달하면 본문 변경 없이 명시한 새 사본을 저장한다.
