# NR-26 ea16d34a 중첩 캐럿·채우기·CLI 변환

작업 17 · R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준은 `ea16d34ae9464686de13ae5abdfc37cb6a40aa7c`다. Git 아카이브 ID를 확인했고 SHA-256은 `3de61e19770587ff8d7e1febdb995f90c56cb011d9add4bd985226a3e6c655dd`이다. 엔진 준비 입력과 패치는 기존 검증 캐시와 같았다. 제품 라이브러리와 CLI는 기준 아카이브에서 빌드했다. [고정 엔진과 빌드 절차](nr-26-ae5f0b50-checkpoint.md#재현)

## 중첩 이모지 캐럿

`nested_cell_snapshot.rs --require-end-caret`를 아카이브의 합성 `nested-cell-state.hwpx`에 실행했다. HWP와 HWPX 모두 문단 끝 이모지 뒤의 저장된 UTF-8 위치와 1쪽의 좌표를 복원했다. 끝 좌표는 HWP (271.773, 249.773), HWPX (271.773, 259.773) DIP이고 높이는 양쪽 13.333 DIP였다. 역방향 F5 블록의 앵커·포커스와 네 셀 영역도 재열기 뒤 유지됐다. 원본 파일과 합성 입력은 바이트가 같았다. 로그 `build/task17/ea16d34a/exact/strict-caret.log`의 SHA-256은 `705b910161d87e89df092c8d802e991b534ef62cb5699ec9f706aed14f303da6`이다. [엄격 검사 실행 옵션](nr-26-caret-agent-find-recheck.md#끝-캐럿--379d43a0)

## 정수·날짜 채우기

별도 비활성 Win32 데스크톱에서 합성 2×3 표의 첫 행을 선택하고, 각 입력의 채우기 대화 상자를 취소한 뒤 승인했다. HWP·HWPX 각각 정수 `007, 010, 013`과 월 단위 날짜 `2024-01-31, 2024-02-29, 2024-03-31`을 확인했다. 취소는 리비전과 인코딩된 스냅샷을 보존했다. 승인으로 리비전이 한 번 증가했고, Undo는 편집 전 바이트를 복원했으며 Redo는 채우기 결과를 복원했다. 기존 대상 저장은 `TargetExists`를 반환했고 그 파일의 표식 바이트가 유지됐다. 새 사본 재열기에서 값과 아래 행의 `보존` 표식을 확인했고 네 원본의 전체 바이트는 그대로였다. 사용자 데스크톱은 전환하지 않았다.

로그 `build/task17/ea16d34a/fill-build/fill-modals.log`의 SHA-256은 `cecb99925e364e9156c47cf37d61c81b965c48d9374245c8c8ed7caa78ef0b48`이다.

아카이브와 동일 기준 라이브러리를 준비한 뒤 다음 명령으로 합성 앱 검수와 CLI 검수 파일을 만든다. `$rustToolchain`, `$mingwBin`과 `$pdfToText`는 기존에 확보된 고정 도구의 경로다.

```powershell
$root = 'build/task17/ea16d34a'
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/fill-source" -TableFill
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/fill-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/fill-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
$env:JUEONY_VERIFY_FILL_CASES = (New-Item -ItemType Directory "$root/fill-corpus").FullName
$env:TEMP = (Resolve-Path "$root/fill-build/tmp").Path
$env:TMP = $env:TEMP
& "$root/fill-build/editor-app-tests.exe" --exact `
  window::window_tabs_test::native_table_fill_modals_cancel_and_apply_in_both_formats `
  --nocapture --test-threads=1
& ./scripts/Verify-NativeCliConversionCorpus.ps1 -Cli "$root/exact/jueony-doc.exe" `
  -FillDirectory "$root/fill-corpus" -CaretDirectory "$root/caret-corpus" `
  -PdfToText $pdfToText -OutputDirectory "$root/cli-verified"
```

## CLI 변환과 감사

앱의 정수·날짜 저장본과 중첩 이모지 원본을 HWP→HWPX 및 HWPX→HWP로 변환했다. 여섯 변환 모두 통과했다. Poppler로 반대 형식의 PDF를 읽어 정수·날짜 값과 합성 표식을 확인했다. 중첩 표는 `ea16d34a_converted_nested.rs`를 같은 라이브러리에 링크해 CLI가 만든 두 파일을 직접 다시 열고, 깊이 2의 `중첩 셀🙂`, 이모지 뒤 캐럿 좌표와 네 셀을 확인했다. [Rust 연결 명령의 공통 옵션](nr-26-0d3a8d4a-checkpoint.md#재현)

정수·날짜 파일의 투영 셀 감사 관측은 변환 전후 각각 0건, 중첩 파일은 양방향 모두 13건이었다. 중첩 감사에는 소유 경로 깊이 2의 글줄 경계 초과가 포함됐다. 같은 변환본에서 감사를 반복했을 때 JSON이 같았고 본문 표식과 파일 이름은 보고서에 들어가지 않았다. 기존 대상과 동일 경로 변환 요청, 0쪽 감사, 손상 원본 변환은 모두 거절됐다. 손상 원본의 새 대상은 생기지 않았고, 합성 원본·앱 사본·기존 대상·변환본 및 CLI 지문을 검사 전후 다시 대조했다. CLI의 PDF 생성에서는 `D2Coding` 경고가 발생했다.

| `build/task17/ea16d34a` 아래 증거 | 결과 | SHA-256 |
| --- | --- | --- |
| `cli-verified/cli-conversion.json` | `AUTOMATED_PASS`, 변환 6건 | `7b073767f0ba71c7d4dbed6145d6285792c49b6dc8cd455511d39da3e32fd075` |
| `exact/converted-nested.log` | 변환본 2개 재열기 통과 | `b9910ae9df60dd9a99e636b3673d31ecb09b2f9a5c55d3e98a73f6fb2651ad6b` |
| `exact/cli-tests.log` | 아카이브 CLI 표적 테스트 6건 통과 | `61afbbc91f8dd83c8e877bf10df793c55597f02df545d942f6ff3829c0ad0e29` |
| `exact/jueony-doc.exe` | 실행한 CLI | `71582feda3fe68ad835c9ff8442cdbdd41037b2f2a2f1362bad19106ca6864cf` |

## 실환경 상태

한글 2024 상호 편집·저장, Agent 실계정, 화면 읽기·실제 IME, 물리 프린터, 오프라인 클린 설치 및 최종 출시는 `NOT_RUN`이다.
