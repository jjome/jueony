# NR-17 원본 저장 충돌과 복구 사본 회귀

2026-11-24 · Windows x64 GNU · 작업 08 · 기준 `514ffa844fbbd5320f2db1056ce302f1ef319978`

## G101 · G102 · N043 · N044

HWP와 HWPX에서 복구본을 게시한 뒤 원본의 교체를 거부하는 Windows 공유 잠금을 연다. 저장 실패 뒤 원본 바이트가 동일한지 확인한다. 잠금을 푼 다음 다른 편집기가 원본을 저장한다. 먼저 열었던 편집기의 저장은 외부 변경 오류를 반환한다. 저장소를 다시 열면 미저장 편집을 별도의 초안으로 복원할 수 있고, 디스크에는 외부 편집기의 파일이 남는다.

데스크톱 회귀는 같은 순서를 두 프로세스로 실행한다. 자식 편집기가 실제 창 타이머로 복구본을 게시하고 잠금 상태에서 저장을 시도한다. 부모가 새 원본을 저장하면 자식이 충돌을 확인한다. 부모는 그 자식만 강제 종료하고 새 편집기의 시작 모달에서 복구를 선택한다. Windows 테스트 소스는 캐시 의존성을 사용한 `rustc --test --emit metadata` 타입 검사를 통과했다. 데스크톱 재실행은 통합 검증에서 진행한다.

## G093 · G094 · N002

2×2 표와 인라인 PNG가 있는 합성 문서를 각각 HWP와 HWPX로 저장한다. 원본을 다시 열고 표 셀을 편집한 후 복구본으로 게시한다. 복원한 초안은 같은 형식과 반대 형식에 각각 새 이름으로 저장한다. 변환한 문서에서 일반 저장을 한 다음 두 결과를 새 편집기에서 열어 표와 셀 수, 한글과 이모지가 포함된 셀, 인접한 빈 셀, PNG 바이트와 그림 크기를 비교한다. 원본 바이트도 다시 비교한다. N002의 개별 변환 필드와 독립 한글에서 여는 복합 코퍼스는 별도 검증 항목이다.

## 재현

준비된 엔진은 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 소스 ID `1bf746d86ab660f6`이다. 시작 전에 준비 매니페스트의 기준과 패치 253개 해시를 확인했다. 기존 Windows GNU 도구 환경에서 Cargo 출력과 임시 프로필 경로를 이 worktree의 `build/nr-17` 아래로 설정한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --test native_recovery_flow
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --bin jueony-editor-native -- window::recovery_process_test::forced_editor_exit_restores_both_native_formats --exact --ignored --nocapture
```

두 번째 명령은 대화형 Windows 데스크톱을 사용한다. `TEMP`와 `TMP`를 이 worktree의 `build/nr-17/test-profiles`의 절대 경로로 설정한다.

캐시된 네이티브 편집기 라이브러리 `libjueony_editor_native-89f280583d51f834.rlib`에 이 worktree의 통합 테스트 소스를 링크한 실행에서 3개가 통과했다. 실행 로그는 `build/nr-17/cached-recovery-flow.log`, Windows 테스트 소스의 타입 검사 로그는 `build/nr-17/process-typecheck.log`에 있다.
