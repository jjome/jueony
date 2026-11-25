# NR-09 본문 치환의 중복 레이아웃 검토

기준은 `71f8f7bdf90a9f6727cc8977c70ab3edf0605463`이며 준비 엔진은 `51a97fdb577378f1`이다. [이전 73쪽 계측](nr-09-a9741aba-edit-phases.md)에서 삭제 레이아웃은 p50 79–169ms, 삽입 레이아웃은 73–154ms였다. 이 수치에는 문단 리플로, 구역 위치 계산, 재조판 및 페이지 나누기 호출이 합쳐져 있다. 당시 CPU는 첫 교차 실행에서 30.53–65.75%였고, 시간은 이 기준 SHA의 새 측정값으로 사용하지 않는다.

## 기존 배치 포트로 줄어드는 범위

`replace_body_scalars`는 원자 편집 스냅샷 안에서 삭제 후 삽입을 호출한다. 준비 엔진의 두 호출은 각각 현재 저장 흐름 끝을 캡처하고 `reflow_paragraph`, `recalculate_section_vpos_with_origin`, `recompose_paragraph`를 실행한 뒤 `paginate_if_needed`에 도달한다. `begin_batch_native`가 설정하는 플래그는 여기서 페이지 나누기만 건너뛰게 한다. `end_batch_native`는 플래그를 해제하고 페이지 나누기를 실행한다. 따라서 기존 배치 포트를 두 호출에 씌워도 두 번의 문단 리플로·구역 위치 갱신·재조판은 그대로 수행된다.

두 호출은 페이지 나누기 뒤 `para_column_map`을 다시 읽어 단이 바뀌면 리플로를 반복할 수 있다. 중간 페이지 나누기를 생략하면 그 비교 입력이 달라질 수 있다. 같은 한 단 구역으로 제한해도 구역 위치는 중간 삭제 직후의 저장 흐름 끝을 읽어 다음 호출에 넘기므로 최종 배치와 저장 레코드가 동일하다는 별도 근거가 필요하다. 검색 일괄 치환 구현은 문단을 직접 수정하고 기본 구역 위치 계산을 사용한다. 캐럿 편집의 원본 문맥을 포함하는 갱신과 이벤트 경로를 보존한다는 계약은 확인되지 않았다.

## 재현과 후속 판정 범위

```powershell
./docs/evidence/native-rust/nr-09-71f8f7bd-check-batch.ps1
```

Windows에서 명령을 실행해 준비 매니페스트의 패치 254개 해시, 삭제·삽입의 순서, 복구 스냅샷 경계, 두 본문 호출의 레이아웃 순서와 페이지 나누기 전용 배치 분기를 확인했다. 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다.

좁은 대안은 기존 배치 포트가 실제 줄이는 **중간 페이지 나누기 비용만** 따로 재는 것이다. 기존 위상 계측에서 `paginate_if_needed` 안의 실제 `paginate` 호출에 타이머를 두고, 73쪽과 4쪽 HWP·HWPX에서 단일 입력과 Shift 경계 치환을 대조하면 이득 상한을 확인할 수 있다. 병목이 그 호출로 좁혀질 경우에만 한 단의 일반 본문을 대상으로 배치 전후에 모든 쪽의 위치·블록 지문, 치환과 Undo/Redo의 HWP/HWPX 저장 바이트, 원본 불변, HWND 선택·포커스와 IME 입력을 비교할 수 있다. 중복 리플로 자체를 없애는 포트는 두 텍스트 변환과 원본 문맥을 함께 다뤄야 하며, 새 고정 엔진 패치는 준비 ID를 바꾸고 Windows 의존 엔진·래퍼·앱의 별도 릴리스 빌드를 요구한다.

이번 검증 범위는 호출 경계까지다. 새 배치 후보, 제품 수정, G042 변경, 엔진 패치 및 새 빌드는 적용하지 않았다. 양형식 저장 바이트·Undo/Redo·IME·포커스의 후보 동등성과 최신 기준의 성능은 실측하지 않았다.

## 76f906c3 소스 후속 · 기존 단일 치환 API

제품 기준은 `76f906c3ef72c4302ea3a11b84510b71f4808b3c`다. 준비 엔진 `14adbbf83c779371`의 매니페스트와 고정 소스 패치 255개의 이름·SHA-256을 대조했다. [이전 포화 상태의 HWP 부분 계측](nr-09-f2734e6d-page-replace-cost.md)은 호출 순서의 관측 근거로만 사용한다.

- [래퍼 단일 문단 치환](../../../engine/rhwp-wrap/src/rhwp.rs#L350)은 UTF-8 범위를 스칼라 위치로 변환하고 한 `atomic_edit` 안에서 [replace_body_scalars](../../../engine/rhwp-wrap/src/rhwp.rs#L1098)를 호출한다. 범위가 비어 있지 않으면 `delete_text_native`, 치환 문자열이 비어 있지 않으면 `insert_text_native`를 실행하고 예상 본문을 대조한다. 실패는 래퍼 스냅샷에서 복원한다.
- 고정 엔진의 `src/document_core/commands/text_editing.rs`에서 삭제(1607행)와 삽입(1438행→1450행)은 일반 본문의 각 단계마다 저장 흐름 끝과 이전 단을 읽고 리플로·구역 세로 위치 계산·재조판 뒤 `paginate_if_needed`를 호출한다. 단이 달라지면 갱신된 `para_column_map`으로 수렴을 시도한다. 삽입은 삭제 뒤 문단의 저장 흐름 끝과 단을 입력으로 사용한다. 따라서 중간 페이지 나누기 생략은 삽입의 입력을 바꿀 수 있다. `queries/search_query.rs:473`의 `replace_text_native`도 같은 삭제·삽입 호출을 이어 붙인다.
- `text_editing.rs:1215`의 기존 `replace_body_text_local_native`는 삭제와 삽입을 먼저 수행한 뒤 공유 리플로·구역 위치 보정·재조판으로 처리한다. 흐름 지문이 바뀔 때 페이지를 나누고 단 변경 시 추가 수렴을 허용한다. 흐름이 같으면 렌더용 본문을 새로 정규화한다. 삭제·삽입 각각 최대 8스칼라이며, 입력에 CR·LF·탭이 있으면 거절한다. 현재 래퍼의 일반 치환은 이 API를 호출하지 않는다. 기존 73쪽 16스칼라 선택은 이 제한을 넘는다. [16스칼라 워크로드](nr-09-9709a827-projection-port.md)
- [캐럿·표시 쪽 포트](../../../engine/rhwp-wrap/src/rhwp.rs#L690)는 편집 후 캐럿 좌표로 대상 쪽을 고른다. 기존 표시 쪽과 캐럿 쪽이 같을 때만 재사용을 요청하므로 돌아갈 쪽이 달라지면 투영이 다시 실행된다. 페이지 나누기를 줄이는 것과 다른 쪽 투영을 재사용하는 것은 독립 후보로 둔다.

가장 작은 후속 후보는 일반 본문의 한 단, 제어 개체가 없는 한 문단과 최대 8스칼라 경계 선택에서만 기존 local API를 대조하는 것이다. 결정적 검사는 재조판 타이머 대신 실제 삭제·삽입, 리플로·재조판, `paginate` 호출과 각 수렴 횟수, 캐럿 조회 및 쪽 트리 생성 횟수를 같은 입력에서 센다. 단일 초회 리플로·재조판과 흐름 변경 시 단일 초회 페이지 나누기는 후보의 기대값이며, 실제 총횟수에는 수렴을 별도로 기록한다. 기본 경로는 앞뒤 스냅샷과 Undo 하나를 유지한다. 후보에서는 양형식의 치환/Undo/Redo 저장 바이트와 재열기, 원본 바이트, 대상과 이웃 쪽의 배치 및 캐럿 좌표가 대조군과 같아야 한다. 16스칼라 원래 시나리오에는 기존 경로를 유지한다.

재현은 고정 엔진 매니페스트를 읽고 `engine/patches`를 이름순으로 정렬해 SHA-256을 대조한 뒤, 위 래퍼 함수와 준비 소스의 `text_editing.rs`, `search_query.rs`, `rendering.rs`에서 각 호출을 읽는 순서다. 이번 후속은 소스 검토다. Rust 빌드, 새 시간 측정, 제품 패치는 수행하지 않았다.

## e1a59164 판정용 8스칼라 프로브

[준비 스크립트](nr-09-e1a59164-local-replace-probe.ps1)는 기준 `e1a591643c843ee4d4ec03115702c30ee8fd9ca2`을 무시 경로에 내보내고 준비 엔진 `14adbbf83c779371`의 패치 255개를 확인한다. 기존 73쪽 합성 검증기의 문서 생성 및 37→38쪽 경계 조회를 재사용한다. 선택을 양쪽 4스칼라씩 총 8스칼라로 줄인다. 실험에서만 환경 변수로 일반 삭제·삽입과 local API를 바꾼다. 두 경로는 같은 래퍼 원자 편집, Undo/Redo, 저장 및 재열기 경로를 사용한다.

```powershell
$root = Join-Path (Get-Location) 'build/rhwp-wrap/nr09-local-fixture'
$source = ./docs/evidence/native-rust/nr-09-e1a59164-local-replace-probe.ps1 -Scratch $root -PreparedEngine $verifiedPreparedEngine
cargo build --offline --locked --jobs 1 --manifest-path "$source/apps/editor-native/Cargo.toml" --target-dir $isolatedCargoTarget --target x86_64-pc-windows-gnu --example nr09_local_replace
$exe = Join-Path $isolatedCargoTarget 'x86_64-pc-windows-gnu/debug/examples/nr09_local_replace.exe'
Remove-Item Env:JUEONY_NR09_LOCAL_REPLACE -ErrorAction SilentlyContinue
& $exe "$root/baseline" 2> "$root/baseline.log"
if ($LASTEXITCODE) { throw 'Baseline failed' }
$env:JUEONY_NR09_LOCAL_REPLACE = '1'
try {
    & $exe "$root/local" 2> "$root/local.log"
    if ($LASTEXITCODE) { throw 'Local candidate failed' }
} finally {
    Remove-Item Env:JUEONY_NR09_LOCAL_REPLACE
}
foreach ($file in Get-ChildItem "$root/baseline" -File) {
    if ((Get-FileHash $file.FullName).Hash -ne (Get-FileHash "$root/local/$($file.Name)").Hash) {
        throw "Output differs: $($file.Name)"
    }
}
foreach ($mode in 'baseline', 'local') {
    $log = Get-Content "$root/$mode.log" -Raw
    foreach ($format in 'hwp', 'hwpx') {
        $region = [regex]::Match($log, "(?ms)^nr09_begin $format\r?\n(.*?)^nr09_end $format\r?$")
        if (!$region.Success) { throw "Missing count region: $mode $format" }
        "$mode $format"
        [regex]::Matches($region.Groups[1].Value, '(?m)^nr09_count (reflow|recompose|paginate|caret)\r?$') |
            ForEach-Object { $_.Groups[1].Value } | Group-Object | Select-Object Name, Count
    }
}
```

두 형식의 원본·치환·Undo·Redo 저장 바이트, 저장 전후 전체 쪽 투영, 캐럿 좌표를 대조한다. 카운트는 치환과 직후 캐럿·표시 쪽 산출 사이만 포함한다. 생성·재열기·검증 조회는 제외한다. 리플로·재조판·페이지 나누기 또는 캐럿 수가 줄어도 바이트·배치·좌표가 하나라도 다르면 적용 후보에서 제외한다. 독립적인 내부 숨은 레코드 검사와 실제 HWND·IME는 이 프로브의 범위 밖이다. 바이트 비교는 숨은 레코드까지 포함한 직렬화의 보수적인 판정으로 사용한다.

이번 작업은 가용 물리 메모리 약 1.8 GiB에서 프로브 준비만 수행했다. Rust 빌드, 실행, 동치 및 카운트 차이 판정은 보류했다. 시간 개선률은 산정하지 않았다.

## dd2b6e79 실행 전 점검

기준 `dd2b6e79be4f8e855d78541e0b787e6bb6ecafbe`에서 기존 프로브 준비 스크립트에 `-Revision dd2b6e79`를 지정했다. 정식 `14adbbf83c779371` 매니페스트의 패치 255개 이름과 SHA-256 확인 및 격리 소스 생성이 완료됐다. 재현은 위 절차에서 준비 명령에 이 옵션을 추가한다. 준비 산출물은 무시 경로 `build/rhwp-wrap/nr09-dd2b6e79/source`에 있고, 예제는 `apps/editor-native/examples/nr09_local_replace.rs`에 생성된다.

오프라인 단일 예제 빌드는 시작 전 점검에서 컴파일 경합으로 차단됐다. 가용 물리 메모리는 최초 2,924,956 KiB, 준비 이후 2,907,768 KiB였으며, 재확인에서 1,830,560 KiB와 Cargo 5개·rustc 9개를 관측했다. 엔진 호출 계측 소스와 동일한 검증 바이너리는 확인되지 않았다. 이 상태에서 Rust 빌드·실행을 시작하지 않았다. 따라서 두 형식 동치, 실제 호출 횟수와 개선률은 미판정이며 제품 적용도 없다.

### dd2b6e79 실행 결과

앞선 메모리 제한이 해소된 뒤 같은 격리 소스에서 Windows GNU Rust 1.93.1, 오프라인 잠금, `--jobs 1`로 예제 한 개를 빌드했다. 일반 앱과 메뉴 수정은 필요하지 않았다. 한 바이너리를 두 모드로 순차 실행했고 둘 다 종료 코드 0이었다. 실행 파일 SHA-256은 `6c271d200ebded373972ec1c40144d88a9d8341ee05ebde6c93c9225bc317494`다.

HWP/HWPX에서 합성 입력의 SHA-256이 모드 간 일치했다. 치환·Undo·Redo의 저장 파일 6개, 각 단계의 전체 쪽 배치 및 캐럿과 재열기 배치 6개, 편집 직후 표시 쪽·캐럿 2개가 모드 간 일치했다. 각 실행에서 원본이 유지됐다. HWPX의 Undo 저장 바이트는 원래 HWPX 파일과 달랐으나 두 모드 사이에서는 정확히 같았다.

| 형식 | 경로 | 리플로 | 재조판 | 페이지 나누기 | 캐럿 |
| --- | --- | ---: | ---: | ---: | ---: |
| HWP | 삭제·삽입 | 2 | 2 | 2 | 1 |
| HWP | local | 1 | 1 | 1 | 1 |
| HWPX | 삭제·삽입 | 2 | 2 | 2 | 1 |
| HWPX | local | 1 | 1 | 1 | 1 |

무시 경로 `build/rhwp-wrap/nr09-dd2b6e79`에 `build.log`, `baseline.log`, `local.log`, `compare.log`와 재현에 사용한 `compare.ps1`을 보존했다. 판정은 이 합성 한 문단의 8스칼라 교차 쪽 사례에 한정한다. Win32 HWND·물리 IME, 다른 문단 구조 및 시간 개선률은 검증하지 않았고 제품 코드는 변경하지 않았다.

## 19c809bd 정상 입력의 교차 쪽 판별

기준 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`. 정식 `14adbbf83c779371`의 패치 255개 이름과 SHA-256을 다시 대조했다. `dd2b6e79` 대비 래퍼 교체 구현과 엔진 패치에는 차이가 없다. 이전 프로브의 동치는 범위를 미리 골라 놓은 합성 입력의 결과다.

[Preview::set_body_selection](../../../apps/editor-native/src/preview.rs#L2223)은 현재 캐럿 쪽을 조회하지만 같은 문단 선택에 대해 앵커 쪽을 보관하지 않는다. [본문 선택 모델](../../../apps/editor-native/src/selection.rs#L13)은 앵커 위치를 보관한다. 위치와 표시 쪽만으로는 양 끝이 서로 다른 쪽에 속한다는 증거가 없다. 엔진 `queries/changed_pages.rs:18`의 `pages_covering_paragraphs`는 범위 양 끝 대신 문단 전체의 커버리지를 계산하고 먼저 `paginate_if_needed`를 부른다. `queries/cursor_rect.rs:406`의 `get_cursor_rect_native`는 정확한 끝점 조회에 쓸 수 있지만 쪽 트리를 조회하거나 생성한다. 이를 편집 전에 두 번 추가하면 이전 프로브가 측정한 1회 캐럿 경로와 달라진다.

좁은 후속 조건은 같은 버전·같은 본문 문단의 양 끝 쪽이 선택을 만들 때 이미 확인됐고, 편집 직전에 그 증거가 선택과 일치하는 경우다. 단일 구역·가로쓰기·한 단의 일반 본문, 제어 개체나 필드·미매핑 주석이 없고 혼합 글자 모양과 공유 배치 자원이 없는 경우로 국한한다. 삭제 8스칼라와 한 글자 치환 외, 형식·쪽·서식 판별이 모호한 경우에는 편집 전에 기존 경로를 고른다. local API를 호출한 뒤에는 오류나 결과 불일치 시 [래퍼 원자 편집](../../../engine/rhwp-wrap/src/rhwp.rs#L629)이 원복하며 삭제·삽입을 다시 실행하지 않는다.

현재 선택 모델에서는 이 조건에 필요한 버전 결합 앵커 쪽 증거를 전달하지 않는다. 그래서 정상 제품 경로에 후보를 넣지 않았다. 다음 대조에서는 기존 [8스칼라 직렬화·레이아웃 프로브](nr-09-e1a59164-local-replace-probe.ps1)와 [실 HWND의 Shift+Right·WM_CHAR 실행기](nr-09-1fd5fe4f-edit-run.ps1)를 짝지어 실제 입력 선택·캐럿과 치환/Undo/Redo 저장·재열기를 검사해야 한다. 편집 전 가드가 추가하는 캐럿 및 쪽 트리 조회도 카운트에 포함한다. 이 기준에서는 새 빌드와 HWND 후보 실행을 수행하지 않았으며 동치나 개선률을 새로 주장하지 않는다.

## 2ed35d81 Win32 마우스 쪽 증거 추적

기준 `2ed35d81fa52a1a9eabf9a7c2a52a42aa5cf96b3`. 공식 `14adbbf83c779371`의 255개 패치 파일명과 SHA-256을 대조했다.

[Win32 드래그 메시지](../../../apps/editor-native/src/window.rs#L638)는 포인터 좌표를 현재 표시 쪽의 좌표로 바꾸고 [Preview::body_hit](../../../apps/editor-native/src/preview.rs#L2190)에 전달한다. [래퍼 hit-test](../../../engine/rhwp-wrap/src/rhwp.rs#L789)의 쪽은 조회 입력이다. 반환값은 본문 `TextPosition`이며 쪽은 포함하지 않는다. `TextDrag`는 문서 버전과 앵커 위치만 보관한다. [동일 문단 선택](../../../apps/editor-native/src/preview.rs#L2224)은 새 캐럿 쪽을 조회하지만 앵커 쪽을 보관하지 않으며, 포인터 경로는 `follow_caret=false`라 표시 쪽을 따라 바꾸지 않는다.

[마우스 휠](../../../apps/editor-native/src/window.rs#L1826)은 현재 용지의 뷰를 스크롤하거나 확대한다. 다른 문서 쪽으로 이동하는 [navigate_document_page](../../../apps/editor-native/src/window.rs#L2271)는 표시 쪽을 바꾸기 전에 `cancel_text_drag`로 앵커가 담긴 드래그를 해제한다. 따라서 마우스를 누른 채 일반 페이지 이동을 거쳐 둘째 쪽에서 드래그를 연장하는 기존 경로에는 두 쪽의 끝점 증거가 함께 남지 않는다. 새 클릭은 새 앵커를 만들며 마우스 캡처가 바뀌어도 드래그가 폐기된다. 단일 쪽 hit-test의 입력 쪽을 따로 보관하는 것만으로는 이 교차 쪽 사례가 성립하지 않는다.

제품 후보는 제출하지 않았다. 키보드·IME·stale 및 지원 밖 경로도 변경하지 않았다. 이 기준에서 새 Win32 실행이나 호출 계측은 하지 않았다. 재현 검토는 위 메시지 분기에서 `begin_text_drag`, `extend_text_drag`, `body_hit`, `set_body_selection`를 읽고 `wheel` 및 `navigate_document_page`의 쪽 이동·캡처 처리를 대조하는 순서다. 기존 격리 8스칼라 프로브의 정합성과 호출 횟수는 위 dd2b6e79 결과에만 해당한다.

## 47baa048 같은 표시 쪽의 8스칼라 Win32 표적

기준 `47baa048922e73b448acf3af8d35a5b032a16133`. [준비 스크립트](nr-09-47baa048-same-page-probe.ps1)는 공식 엔진 `14adbbf83c779371`의 255개 패치 해시를 확인하고, 무시 경로에만 기존 Win32 선택·WM_CHAR 실행기와 실험 분기를 연결한다. 쪽 경계의 앞에서 끝나는 8스칼라 선택을 만들고 양 끝이 같은 표시 쪽에 있는지 확인한다. 정상 Shift 선택과 WM_CHAR를 사용하며, 실험 분기의 지원 범위에는 제어 개체가 없는 일반 본문, 전체 문단에 글자 모양 레코드 하나, 삭제 8스칼라와 삽입 1스칼라만 포함한다. 그 외에는 편집 전에 기준 경로를 고른다. 지역 편집에 진입한 뒤 실패하면 기존 원자 편집이 원복하며 다른 편집 경로를 재시도하지 않는다.

정상 동작의 검증 조건은 다음과 같다. 오프라인 Windows GNU Rust 1.93.1 도구와 검증한 의존 캐시를 사용한다.

```powershell
$scratch = Join-Path (Get-Location) 'build/rhwp-wrap/nr09-47baa048-replay'
$source = ./docs/evidence/native-rust/nr-09-47baa048-same-page-probe.ps1 -Scratch $scratch
cargo test --offline --locked --no-run --jobs 1 --manifest-path "$source/apps/editor-native/Cargo.toml" --target-dir $isolatedCargoTarget --target x86_64-pc-windows-gnu --features native-window-performance,native-isolated-desktop-tests --bin jueony-editor-native native_large_document_baseline
```

기존 [격리 실행기](nr-09-1fd5fe4f-edit-run.ps1)의 실행 목록을 `'long'` 하나로 제한한다. `JUEONY_NR09_LOCAL_REPLACE` 미설정·설정에서 같은 바이너리를 실행한다. `nr09_snapshot` 행의 형식·경로별 치환/Undo/Redo 파일 해시·전체 재열기 조판 해시·캐럿을 일치시킨다. 부모의 합성 원본 해시 보존도 확인한다. `nr09_begin cross`~`nr09_end cross`는 기존 하니스의 로그 이름을 재사용한 같은 쪽 선택 구간이다. 그 사이의 리플로·재조판·페이지 나누기·캐럿을 세고, local 경로가 선택되었는지 두 경로의 카운트를 대조한다. 동일 글자 모양 레코드 여부는 실험 분기에서 확인한다. 표시 쪽은 하니스의 fixture 검증 조건이며 이 스크립트의 실험 분기를 일반 제품의 자격 판정으로 사용할 수 없다.

가용 물리 메모리가 2,964,984 KiB에서 1,014,016 KiB까지 줄었고 다른 Cargo 2개 및 rustc 6개가 관측돼 빌드와 실행은 보류했다. 새 제품 경로나 시간 개선률을 제출하지 않았다.

### 같은 쪽 Win32 프로브 재개 점검

준비 커밋은 `dc2cf996ea91f752548861fc016d4783104d94c2`, 제품 기준은 `47baa048922e73b448acf3af8d35a5b032a16133`이다. 기존 무시 경로 `build/rhwp-wrap/nr09-47baa048-verify/source`의 준비 엔진 ID `14adbbf83c779371`과 255개 패치 매니페스트를 확인했다. 같은 경로의 `build.ps1`에 기존 캐시, 오프라인 잠금, `--jobs 1`의 표적 빌드 명령을 준비했다.

전용 작업을 시작할 때 가용 메모리는 1,969,912 KiB였다. 대기 중 1,215,356 → 642,032 → 2,149,844 → 546,004 KiB를 관측했다. 잠시 2 GiB를 넘은 시점에도 Cargo 5개·rustc 4개가 실행 중이었고, 마지막에는 각각 7개·6개였다. 새 링크는 시작하지 않았다. 기존 바이너리 중 이 계측 소스와 일치한다고 검증된 것은 확인되지 않아 실행에 사용하지 않았다. 치환·Undo/Redo의 파일 바이트, 전체 조판, 캐럿 및 리플로 횟수는 미측정이며 제품 적용은 보류한다.

### 같은 쪽 Win32 실행 결과

기존 준비 커밋 `151941b8c0b367cb97a1d1427140e11ffc9d69b6`에서 가용 메모리 6,398,656 KiB로 오프라인 단일 잡 표적을 시작했다. 엔진 컴파일 중 1,306,688 KiB까지 내려갔고 최종 앱 링크 전 점검에서는 6,152,520 KiB였다. 한 번 빌드해 두 모드를 순차 실행했다. 바이너리 SHA-256은 `d88def055d129fefefa6ecf2f8c730926b1d94364e9f02b0750372af2f75ccaf`다. 격리 사본의 자식 시간 제한만 180초에서 420초로 늘렸다. 일반 제품 경로는 변경하지 않았다.

합성 HWP·HWPX의 같은 37쪽에서 8스칼라를 선택하고 `WM_CHAR`로 바꿨다. 실제로 수집한 모든 치환·Undo·Redo의 저장 바이트 SHA-256, 저장 후 재열기 전체 조판 SHA-256 및 캐럿 좌표가 두 모드에서 일치했다. 단계별 기록은 기준 11개, local 12개다. 기준 HWPX의 둘째 Redo는 자식 제한 시간으로 로그에 남지 않았다. 기준 전체는 종료 코드 101, local 전체는 0이다. 원본 바이트 불변 단언은 두 모드의 HWP 및 local HWPX에서 완료됐고 기준 HWPX에서는 실행되지 않았다.

완료된 `WM_CHAR` 교체 구간은 모드마다 형식별 2개다. 양형식에서 기준 리플로·재조판·페이지 나누기는 각각 2회, local은 각각 1회였다. 캐럿 조회는 양쪽 모두 1회였다. 제품 자격 판단의 일반화와 시간 개선률은 검증하지 않아 적용을 보류한다.

무시 경로 `build/rhwp-wrap/nr09-47baa048-verify`의 `build.log`, `baseline-launch.log`, `local-launch.log`, `compare-win32.log`에 명령과 판정 결과가 있다. 원시 로그의 SHA-256은 기준 `7ad60e6eec1e6600d6600f6e6aed40b74babc9ffae7b1d21cb7690f51ae7a9f9`, local `67ad5fe03579cf9a9e0797677a7c47a6abd51fbbc62a08a0497810d06435649f`다.

### 일반 편집 경로 이식 검수

기준은 `b2bf80f4cc842bf464d9eda10b7645e2a1b79eed`, 준비 엔진은 `14adbbf83c779371`이다. 공식 준비 매니페스트의 255개 패치와 준비 소스를 검증했다. 후보는 마우스 선택 양 끝에서 기존 캐럿 조회로 얻은 표시 쪽·문서 버전·끝 위치가 유지될 때만 `WM_CHAR`에 그 증거를 넘긴다. 래퍼는 제어 개체와 혼합 글자 모양이 없는 가로 한 단의 본문에서만 Unicode 8스칼라를 한 글자로 바꾸는 지역 편집을 시도한다. 검수 입력은 빈 첫 문단, 선택을 포함한 둘째 문단, 강제 쪽 나누기로 생긴 빈 후속 문단을 두 형식으로 저장한 합성 파일이다.

무시 경로 `build/rhwp-wrap/nr09-production-candidate.patch`의 SHA-256은 `dc2d48b3637e6e8bd4c983b7553079cf93481ba496f4a36111e74c3ae997d589`이다. 고정 기준의 격리 사본에 이 패치를 적용한 뒤, 기존 Windows GNU 도구와 준비 엔진으로 아래 표적만 실행한다.

~~~powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native native_same_page_pointer_short_replacement_matches_regular_edit
~~~

첫 실행에서 HWPX 저장 바이트가 달랐다. 두 ZIP을 풀어 비교하면 `Contents/section0.xml`의 마지막 빈 문단에서 기존 경로가 출력한 `hp:linesegarray`가 후보 출력에는 빠졌다. 이 차이로 제품 이식을 보류한다.

단계별 재실행은 종료 코드 101이며 불일치는 단일 글자 모양 HWPX의 첫 `WM_CHAR` 직후 한 건이었다. 두 ZIP은 각각 8,100바이트이고 첫 차이는 0부터 세어 3,538번째 바이트에 있다. HWP의 모든 단계, 양형식의 Undo·Redo, 혼합 글자 모양과 표시 쪽 전환 후의 기존 경로는 바이트가 일치했다. 양형식의 전 단계에서 재열기 전체 조판, 캐럿 좌표, 합성 원본 바이트 검사가 통과했다. 이번 일반 경로 후보에는 호출 수 계측을 붙이지 않았으므로, 앞 절의 리플로 횟수를 이 후보의 측정으로 사용하지 않는다. 다음 후보를 적용하기 전에 편집하지 않은 후속 문단도 기존 직렬화와 일치한다는 조건을 검증해야 한다.

원시 로그는 무시 경로 `build/rhwp-wrap/nr09-production-win32-final.log`와 `build/rhwp-wrap/nr09-production-win32-phases.log`에 있다.

### 마지막 빈 문단의 저장용 줄 상태 추적

고정 엔진 `14adbbf83c779371`에서 기존 래퍼의 `rhwp.rs::replace_body_scalars`는 `delete_text_native`와 `insert_text_native`를 각각 호출한다. 두 엔진 명령은 `document_core/commands/text_editing.rs`에서 `begin_completed_native_edit` → 대상 문단의 줄 재계산·구역의 세로 좌표 조정·페이지 배치 → `finish_completed_native_edit`를 거친다. 반면 `replace_body_text_local_native`는 대상 문단을 다시 조판하고 `recalculate_section_vpos`로 그 문단부터 구역 끝까지 기존 줄의 좌표를 이동한다. 이 함수는 줄 레코드가 없는 문단을 건너뛰고 새로운 줄 레코드나 완료 소유권을 발행하지 않는다. 지역 교체는 문단 흐름 서명이 바뀔 때 페이지를 다시 배치하며, 그 외에는 대상 문단의 렌더 상태만 갱신한다.

저장용 완료 상태를 발행하는 곳은 `document_core/native_computed_rows.rs::finish_completed_native_edit`다. 작업 전의 소유권 검사에 통과한 문단을 대상으로 **편집 구역 전체**를 다시 배치해 실제 쪽과 단 기준에서 줄 오프셋을 수집한다. 편집 문단 뒤의 문단도 대상이 될 수 있다. `CompletedRows`가 발행되면 현재 조판 입력이 바뀌므로 같은 구역을 한 번 더 배치한다. `authorize_completed_native_export`는 현재 프레임에 여전히 들어맞는 완료 상태를 출력 스냅샷에서 승인한다. HWPX의 `serializer/hwpx/section.rs`는 다른 축 검사를 통과한 합성 줄에 대해 이 승인 또는 별도의 현재 프레임 투영 등이 있을 때만 줄 배열을 출력한다. 따라서 XML 생성기나 대기 XML까지 손을 댈 필요 없이, 편집 완료와 출력 스냅샷 사이에서 소유권이 어디까지 연결되는지 볼 수 있다. ZIP 비교만으로 기존 출력이 어떤 승인 또는 투영 분기를 탔는지는 판별할 수 없다.

[합성 진단](nr-09-hwpx-tail-row-diagnostic.ps1)은 위 첫 Win32 로그의 두 ZIP을 메모리에서 읽는다. `Contents/section0.xml`의 마지막 본문 문단이 두 출력에서 모두 비었고, 기준에만 쪽 상대 위치 0의 줄 하나가 있으며, 그 줄 배열 하나를 제외한 섹션 XML 전체가 같은지 검사한다.

~~~powershell
./docs/evidence/native-rust/nr-09-hwpx-tail-row-diagnostic.ps1 -Win32Log build/rhwp-wrap/nr09-production-win32-final.log
~~~

진단은 PASS였다. 입력 로그 SHA-256은 `d7b5e8e28a6fba6cd62ee98af555159fdfb91fc2c85e7b1f68d3324b4adb4473`이다. 새 링크나 타이밍 측정은 수행하지 않았다. 기존 완료 함수를 그대로 연결하는 접근은 소유권 발행 시 구역 전체 배치를 두 번 수행한다. 이 합성 단일 구역에서는 그 범위가 문서 전체이므로 한 번 조판이라는 후보 조건을 충족하지 못한다. 전체 배치를 호출하는 접근은 보류하고, 후속 엔진 검수에서 마지막 문단의 라이브 줄 플래그·완료 소유권과 저장 직전의 프레임 투영 선택을 대조할 수 있다.

### 73쪽 Win32 입력과 저장 사이의 계측 경계

`a3f2de1a0373295c23726eb32a7b238c345e83f3` 기준에서 기존 73쪽 로그와 실제 실행 사본의 `window_large_document_performance_test.rs::edit_scope_trial`을 대조했다. `cross`는 하니스의 기존 이름이다. 이 실행의 선택은 문단 33의 37→37쪽에서 끝났고, 8스칼라·22바이트였다. 종료된 형식은 각각 워밍업 이후 표본 한 건만 CSV에 출력했다.

| 기존 로그 | Shift 선택과 페인트 (ms) | 동기 WM_CHAR (ms) | 입력부터 강제 페인트 완료 (ms) |
| --- | ---: | ---: | ---: |
| 기준 HWP | 95.340 | 4203.317 | 4214.541 |
| 지역 HWP | 47.764 | 1513.870 | 1519.587 |
| 지역 HWPX | 92.170 | 1710.231 | 1719.807 |
| 기준 HWPX | 미출력 | 미출력 | 미출력 |

출처는 무시 경로 `build/rhwp-wrap/nr09-47baa048-verify`의 `baseline-launch.log`, `local-launch.log`, `compare-win32.log`와 비교 로그의 두 `raw=` 경로에 있는 `edit-1-long.log`다. `cross_paint`는 프레임 시간에서 동기 전달 시간을 뺀 값이며, 무효 영역 조회와 강제 페인트 사이의 하니스 비용도 포함한다. 세 완료 표본에서 시간은 대부분 동기 메시지 안에서 소비됐다. 그러나 메시지 내부의 리비전 확정 시점과 표시 쪽이 결정되는 시점에는 시계가 없고, 선택 측정과 입력 측정은 서로 다른 시작 시각을 썼다. CPU 사용률은 기준 68.37%, 지역 74.34%였고 빌드 프로세스가 동시에 실행됐다. 기준 HWPX는 두 번째 Redo에서 끝나 형식별 집계 줄을 출력하지 못했다. 숫자는 관측한 구간의 경계를 드러내며 경로 간 개선률을 판정하기에는 부족하다.

기존 `nr09_snapshot`은 프레임 및 본문 확인 뒤 메모리 직렬화, 재열기, 전체 쪽 검증을 하고 해시를 기록한다. `WM_COMMAND` 저장, 리비전이 붙은 `SaveReceipt`, 파일 쓰기 소요 시간은 이 로그에 없다. 이전 교차 쪽 Undo 하니스의 저장·재열기 결과도 다른 리비전과 작업이므로 이 로그에 이어 붙일 수 없다. 이미 링크된 바이너리에 없는 경계는 같은 입력을 다시 실행해도 측정되지 않아 재실행 및 새 빌드는 생략했다.

다음 한 번의 격리 계측에서는 동일한 단조 시계와 작업 ID로 선택 시작/끝, `WM_CHAR` 진입, 편집 결과가 Preview의 새 `DocumentVersion`으로 채택되는 지점, 표시 쪽 결정과 메시지 반환, 첫 페인트 완료를 기록한다. 문서 ID는 유지되고 리비전만 전진하는지, 선택 양 끝과 각 페인트의 쪽이 예상과 맞는지 같은 레코드에 넣는다. 이어 동일한 합성 파일에 일반 저장 명령을 한 번 전달해 `Host::save_document`의 `editing.encode`와 `FileBinding::save`의 실제 파일 쓰기를 분리하고, 저장 영수증 버전이 편집 후 버전과 일치하는지 확인한다. 저장 후 해시·재열기와 원본 보존 검증은 타이머 밖에서 별도 기록한다. 이 경계는 vendor 계측이나 추가 레이아웃 조회 없이 편집·프레임·직렬화·파일 쓰기 중 다음 조사 대상을 정할 수 있다.

### 공식 256패치에서의 적용 자격 판정

제품 기준 `fb536c9567930a7aec2ba81f7872ef7dd1fa5727`. 공식 준비 엔진 `2d33cc40da36477e`의 256개 패치 이름과 SHA-256을 기준 트리에서 대조했다. 255→256의 유일한 신규 패치는 `document_core/commands/object_ops/shape.rs`의 사각형 치수 변경이다. 지역 치환, 완료 상태, 일반 HWPX 출력, 프레임 출력, 섹션 직렬화에 쓰이는 준비 소스 8개는 255 준비 사본과 바이트가 일치한다. 래퍼의 `replace_text` → `replace_body_scalars`도 기준 사이에서 동일하다. 이 대조는 신규 256 바이너리 실행을 대신하지 않는다.

최소화한 기존 Win32 재현은 한 구역 세 문단이다. 첫 문단을 비워 두고 둘째에 `앞 가나다라마바사아 뒤`를 입력한 뒤 그 끝에서 명시적으로 쪽을 나눈다. HWPX로 저장·다시 열고 한 글자 모양 안의 `가나다라마바사아`를 같은 쪽에서 선택해 `WM_CHAR`로 `검`으로 바꾼 직후 인코딩한다. 기존 래퍼의 `delete_text_native → insert_text_native` 출력에는 셋째 문단(`pageBreak=1`)에 `textpos=0`, `vertpos=0`, `flags=0x80060000`인 합성 줄이 하나 있다. `replace_body_text_local_native` 출력에는 이 배열이 없다. [합성 진단](nr-09-hwpx-tail-row-diagnostic.ps1)을 실행해 세 문단 구조, 명시적 쪽 나누기, bit31, 배열을 빼면 섹션 XML 전체 일치를 확인했다. 첫 문단을 제거하거나 쪽 나누기를 뺀 경우도 실패하는지는 실험하지 않았다.

저장 호출을 더 좁히면 `export_hwpx_native_with_report`의 단일 쪽 표준 투영과 캡션 투영은 이 2쪽·캡션 없는 입력에서 제외된다. 남은 경로 중 명시 쪽 나누기를 처리하는 `CurrentDocumentFramesCandidate::from_core`는 총 16쪽까지만 받고, 각 프레임의 확정 trace가 현재 구역 원본과 일치할 때 빈 문단의 새 줄도 쪽 상대 좌표로 투영할 수 있다. 지역 경로는 줄 수와 상대 전진량이 같으면 확정 페이지 배치 대신 대상 문단의 렌더 상태만 갱신한다. 그래서 현재 원본과 맞는 trace를 요구하는 저장 증명을 이 경로에서 보장할 수 없다. 출력의 bit31은 합성 줄임을 증명하지만, 일반 편집의 완료 승인과 현재 프레임 투영 모두 같은 플래그를 쓸 수 있어 이 ZIP만으로 실제 발행 분기나 지역 편집의 흐름 분기값을 단정할 수 없다.

73쪽 기존 대조군은 별개다. 명시 쪽 다중 프레임 투영의 16쪽 한도 밖이며, 저장·재열기 전체 조판·캐럿은 기존에 기록된 두 형식의 표본에서 일치했다. 대조군 HWPX의 두 번째 Redo는 미수집이다. 합성 3문단의 실패가 73쪽에서도 재현됐다는 증거는 없다. 이번에는 기존 73쪽 로그와 작은 실패 로그만 재사용했으며 새 링크나 저장·Undo 실행은 하지 않았다.

명시 쪽 나누기 뒤 빈 문단이 있는 입력을 기존 경로로 보내면 확인된 재현은 피할 수 있다. 그 조건을 통과했다고 다른 문서의 저장 동치를 보장할 수는 없다. 지역 조건인 같은 리비전·쪽·문단·글자 모양·선택 길이로는 구역의 다른 저장용 줄이나 현재 프레임 투영 가능 여부를 증명할 수 없다. 제품 결정은 두 형식 모두 기존 경로 유지다. 다음 후보의 선행 조건은 엔진이 기존 전체 배치를 추가하지 않고 저장 상태가 그대로 재사용됨을 명시적으로 증명하거나, 기존과 같은 저장 상태를 발행하는 것이다. serializer 변경이 필요하다고 판정할 근거는 없다.
