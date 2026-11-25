# NR-12 A037/A038 빈 행·열 삭제

기준은 로컬 main `f2253462`다. 단순 표의 가운데 빈 행과 빈 열을 실제 Agent 메뉴에서 제안·확정하고, Windows 격리 데스크톱에서 합성 OpenAI 응답을 루프백으로만 받는다.

HWP와 HWPX에서 대상 위치에 내용이 있는 경우와 선택한 셀은 비어 있지만 같은 행·열의 다른 셀에 내용이 있는 경우를 거절한다. 작업자 응답 전 선택·편집·탭 변경을 거절하고, 최종 확인창이 열린 뒤 탭을 바꾸거나 원래 빈 셀을 편집한 상태에서 승인해도 삭제를 거절하는지 확인한다. 확인 중 편집을 강제하는 테스트에서는 그 입력만 한 번 Undo로 돌아와야 한다.

양형식 모두 성공과 Undo 상태를 동일 형식의 새 파일로 저장하고 다시 연다. 살아남은 모든 셀의 논리 주소, 너비·높이, 본문을 원래 셀과 대조한다. 이전 원본 파일 바이트와 한 번의 Undo 경계를 함께 검사한다. 기존 거절, 보호·반복 제목·캡션 및 늦은 작업자 완료 회귀를 같이 실행한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --test-threads=1 --nocapture native_openai_a037_empty_row_delete_menu native_openai_a038_empty_column_delete_menu
```

오프라인 의존성과 기존 고정 엔진을 재사용한 전용 명령은 `build/rhwp-wrap/nr12-empty-strips/run.ps1`이다. `checked.log`에서 A037 1건과 A038 1건이 통과했다. 검증 보강만 적용했다. 전체 테스트와 정규 릴리스는 실행하지 않았다.
