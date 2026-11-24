# NR-18 N018 재실행 Undo·Redo 정책

기준은 `24369ef1aa57756f4ab68792768e7095e7071950`이다. 네이티브의 Undo·Redo 체크포인트는 열린 엔진 문서의 프로세스 내 이력에만 있다. 탭 변경과 같은 세션의 저장 및 다른 이름 저장은 동일 엔진 문서의 이력을 유지한다. 파일이나 자동 복구 초안을 새로 열면 이력은 빈 상태에서 시작한다. 복구 초안은 검증한 형식의 문서 바이트를 파일 연결이 없는 새 문서로 열며, 초안 ID는 복구 저장소의 항목을 식별한다. 탭 ID와 문서 버전은 열린 세션에서 검증할 때만 사용한다.

재실행 시 적용할 정확한 직전 작업 레시피, 동일 토큰 이벤트 및 검증된 저장 전이의 네이티브 연결은 현재 범위 밖이다. 이 후보는 기존 동작을 검증하며 제품 소스의 이력·복구 로직에 변경을 추가하지 않는다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native saved_history_restart
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native forced_editor_exit_restores_both_native_formats -- --ignored
```

Windows GNU Rust 1.93.1과 기존 준비 엔진을 사용했다. 합성 파일, 업무 프로필 및 격리 Windows 데스크톱을 사용했으며 TEMP와 빌드 출력을 작업 트리의 무시 경로에 뒀다.

정상 종료 검사 `saved_history_restart` 2건이 통과했다. HWP·HWPX의 문서 저장 세션에서 사본 저장 전후의 탭 ID와 문서 ID를 확인했다. 같은 세션에서 Undo·Redo가 동작하고 새 프로세스가 저장된 두 파일을 열면 양쪽 탭의 Undo·Redo가 비어 있었다. 사본과 원본 파일 바이트를 확인했다. 이 시나리오의 다른 이름 저장은 편집기의 문서 저장 세션에 합성 경로를 넘겼으며, 셸 파일 선택기는 최종 검사 범위에 포함하지 않았다.

기존 강제 종료 검사 1건이 두 형식으로 통과했다. 자동 복구 타이머의 초안 ID와 파일이 유지됐고, 새 프로세스의 복구 탭과 외부 변경 원본 탭에서 기존 Undo·Redo가 비어 있었다. 복구 탭의 첫 새 편집만 Undo·Redo에 들어갔으며 Undo 뒤의 저장 사본은 초안 내용이었다. 외부에서 바꾼 원본과 복구 체크포인트 바이트를 보존했다.

로그는 `build/rhwp-wrap/nr18-n018-bin-saved_history_restart.log`와 `build/rhwp-wrap/nr18-n018-bin-forced_editor_exit_restores_both_native_formats.log`에 있다. 표 셀과 개체별 직전 작업의 레시피 재생, 실행 중이던 요청의 연속성, 탭 배치 전체의 자동 복원, 한글 2024 비교는 이번 검증 범위 밖이다.
