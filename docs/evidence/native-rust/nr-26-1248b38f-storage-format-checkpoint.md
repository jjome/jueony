# NR-26 1248b38f 파일 보호·구역·글꼴·표 계산

작업 17 · R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준은 `1248b38f8159bce950c0f741eded51e910bf960c`다. 아카이브에서 커밋 ID를 확인했다. 아카이브 SHA-256은 `c9766178f52b196883ef2b6257935099dd48fdc1b0cce6cfb30f19ad911e003d`이다. 엔진 준비 입력과 패치 253개는 기존 검증 캐시와 같았다. 아카이브에 앱·래퍼, 공용 저장 소스와 합성 참고 코퍼스를 포함했다. [고정 도구와 아카이브 절차](nr-26-ae5f0b50-checkpoint.md#재현)

## 잠금과 강제 종료

`forced_editor_exit_restores_both_native_formats`에서 HWP와 HWPX 각각 실제 Windows 타이머로 복구 초안을 발행했다. 잠금으로 저장이 거절된 뒤 원본 바이트와 초안을 확인했다. 다른 프로세스가 원본을 다시 저장했을 때 편집기는 외부 변경을 덮어쓰지 않았고, 작성 자식만 강제 종료한 뒤 복구 자식이 초안을 열었다. 외부에서 커밋한 바이트는 유지됐다.

저장 기준 검사 14건은 배타 잠금, 읽기 전용 대상, 원본 삭제·교체, 검증 읽기 실패, 임시 파일 정리와 잠금 해제 후 재시도를 검사했다. 복구 통합 검사 3건은 잠금·외부 변경 뒤 확정 초안, 바인딩 없는 재열기, 양방향 변환에서 표와 그림 보존을 검사했다.

## 파일 손실과 양형식 편집

| 검사 로그 | 통과 | 확인 사항 |
| --- | ---: | --- |
| `native_multipage_storage.log` | 3 | HWP·HWPX의 다중 쪽과 중첩 표 저장·복구. 손실 예상 HWPX→HWP 변환은 `ContentLoss`로 거절해 새 대상을 만들지 않았다. 기존 대상 지문과 원본 바인딩은 유지됐다. |
| `native_section_break.log` | 1 | 양형식의 구역 나누기, 기존 쪽 나누기 보존, 단일 Undo와 재열기. |
| `native_body_fonts.log`, `font-menu-contract.log` | 2 | 이모지를 포함한 UTF-8 선택에서 글꼴 변경이 주변 글꼴과 기존 밑줄을 보존했다. 유효하지 않은 범위·글꼴 ID를 거절했고 양형식 재열기와 Undo/Redo를 확인했다. |
| `native_table_values.log`, `native_table_formula_fill.log` | 4 | 수동 값과 가로·세로 수식의 참조 및 계산값을 양형식에서 확인했다. 잘못된 수식·목적 셀 거절 뒤 원본 인코딩과 Redo가 유지됐다. |
| `manual-calculation-menu.log` | 1 | 격리 Win32 계산 대화 상자의 취소, 입력 오류, 적용과 사본 재열기를 양형식에서 확인했다. 자체 작업자와 상위 테스트가 종료 코드 0으로 끝났다. |

위 결과를 포함해 자식 프로세스 10개와 상위 테스트 29건이 통과했다. 수동 표 계산 작업자는 데스크톱이 사용 중이라는 진단을 기록하고 그 핸들의 회수를 프로세스 종료에 맡겼다. 사용자 데스크톱 전환은 없었다.

`build/task17/1248b38f/verified/checkpoint.json`은 `AUTOMATED_PASS`이며 SHA-256은 `7cf146fb322f7815760a3aadc30aa6c79c745be05545dbaf3a3412a5dd099177`이다. `forced-recovery.log`의 SHA-256은 `0f1c17e13cbf49a2cf98cec72ff01d43040217e130c3b2d47b3c9a2077f4928b`이며 모든 로그와 바이너리 지문은 JSON에 기록했다.

## 재현

`Build-NativeCheckpointProbe.ps1`로 위 기준의 래퍼, 라이브러리와 앱 테스트를 `-IsolatedDesktopTests`로 빌드한다. 같은 라이브러리로 아카이브의 아래 테스트 파일을 `rustc --test`로 링크한다. 직접 의존에는 같은 체크포인트의 `rhwp_wrap`과 작업 17 캐시의 `png` 0.18.1, `sha2` 0.10.9, `tempfile`, `serde`, `serde_json`을 지정한다. [Rust 연결 명령의 공통 옵션](nr-26-0d3a8d4a-checkpoint.md#재현)

- `native_recovery_flow.rs`
- `native_multipage_storage.rs`
- `native_section_break.rs`
- `native_body_fonts.rs`
- `native_table_values.rs`
- `native_table_formula_fill.rs`

실행기는 사례마다 새 임시 디렉터리와 테스트 자식 프로세스를 사용하고, 테스트 수·종료 코드·실행 파일과 로그 지문을 기록한다. 강제 종료 검수 자체가 합성 저장 자식과 복구 자식을 별도 비활성 Windows 데스크톱에 연결한다. 작성 자식만 강제 종료한다.

```powershell
$root = 'build/task17/1248b38f'
& ./scripts/Verify-NativeRecoveryCheckpoint.ps1 -CheckpointBuild "$root/exact" `
  -OutputDirectory "$root/verified"
```

## 실환경 상태

설치된 한글 2024와 상호 편집, 물리 두벌식 입력과 화면 읽기, 외부 Agent 실계정, 실제 물리 인쇄 및 최종 출시는 `NOT_RUN`이다.
