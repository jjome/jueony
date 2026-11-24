# NR-16 G018 · 지원 밖·취소·무변경 판정

기준 `04aab355`, 로컬 ref `codex/jueony-g018-native-verdicts`. 기존 메뉴와 Agent 알림을 사용한다. 셀 계산과 정수·날짜 채우기는 실제 값이 바뀌었을 때만 적용을 알린다. 구역 용지의 범위 선택·설정 취소, 동일 설정 확정과 잘못된 범위는 각각 다른 안내를 표시한다.

## 판정 매트릭스

| 진입점 | 입력과 기대 판정 | 문서·이력 검사 |
| --- | --- | --- |
| 표 계산 | 범위를 벗어난 참조는 오류, 셀에 이미 있는 결과는 무변경 | 오류 뒤 확인 버튼이 변경을 적용하지 않는다. 무변경 뒤 버전이 같고 Undo는 직전 실제 입력을 되돌린다. |
| 정수·날짜 채우기 | 사용자 거절은 취소, 저장·재열기 후 동일 시퀀스 반복은 무변경 | 신규 적용에서만 리비전이 늘고 Undo/Redo가 값을 변경한다. 재열기 후 동일 시퀀스는 바이트·버전·Undo를 유지한다. |
| 구역 용지 범위·전체 | 역순·문서 밖 범위는 각각 오류, 두 단 구역 포함은 지원 밖, 모달 취소와 같은 설정은 각각 취소·무변경 | HWP/HWPX 원본 바이트와 리비전 및 Undo가 유지된다. 유효한 범위는 해당 구역만 바뀌고 저장·재열기와 Undo가 된다. |
| Agent 검토 | 미등록 도구·검토 밖 슬롯·바뀐 선택은 오류, 같은 본문은 무변경, 사용자 닫기·취소는 취소 | 잘못된 요청은 적용 메시지를 예약하지 않는다. 양형식에서 리비전·Undo·원본을 유지한다. |
| Agent 지연 적용 | 승인 뒤 원본 파일이 바뀌면 원본 변경 오류 | 외부에서 저장한 HWP/HWPX 바이트, 열린 문서의 본문·리비전·Undo를 각각 유지한다. |
| 변환 보호 | HWP 예약 글상자와 복합 HWPX 변환에 내용 손실 오류, 점유 대상에는 파일 존재 오류 | 실패한 변환 파일이 생기지 않고 원본·점유 대상의 바이트를 보존한다. 원본 형식 사본은 저장할 수 있다. |

## 재현 환경

Windows GNU Rust 1.93.1, LLVM-MinGW, 고정 rhwp `51a97fdb577378f1`와 기존 오프라인 Cargo 캐시를 사용했다. 관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다. 빌드는 기존 엔진·캐시가 있는 고정 소스 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 실행했다. 소스 패치의 역적용 검사와 변경 Rust 경로 7개의 Git 정규화 블롭 대조 결과가 일치했다.

```powershell
cargo build --locked --offline --jobs 2 --release --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --no-run --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

Win32 표적은 위 Cargo가 표시한 바이너리를 비활성 데스크톱과 개별 합성 TEMP·TMP·APPDATA·LOCALAPPDATA에서 순차 실행한다. 정확한 필터 및 기본 제외 표적의 `--ignored` 지정은 로그 폴더의 `g018-verified-win32.ps1`에 있다. Agent 런타임은 로컬 합성 응답을 사용한다. 실제 키·계정·문서/프로필 및 전체 Cargo는 이번 판정 범위에 포함하지 않았다.

일반 릴리스 및 합성 테스트 바이너리의 빌드 종료 코드는 0이다. 일반 실행 파일 SHA-256은 `630d5611ac06c6794f49154b87b5aa5e6eaa831e843c6870eaedc3e0366d9ecd`이다. 원시 로그와 SHA-256 목록은 관리 worktree의 `build/rhwp-wrap/g018-evidence`에 있다. 초기 실행에서 계산 모달 드라이버가 다른 테스트의 로캘을 전제로 실패했고, 다음 빌드에서는 이전 실행 중인 EXE가 링크 출력을 잠갔다. 무변경 전용 드라이버와 순차 링크로 바로잡았다. 채우기 추가 검수의 테스트 소스 소유권 오류도 수정 후 다시 빌드했다.

최종 격리 실행은 13개 표적에서 통과 13, 실패 0이다. 실제 창·모달 표적 12개와 같은 바이너리의 Agent 사본 검사 도메인 표적 1개를 포함한다. 구조화된 오류 응답은 네 제공자의 합성 루프백으로 검사했다. `g018-verified-win32-status.log`에서 모든 표적의 종료 코드와 단언 결과를 확인할 수 있다.
