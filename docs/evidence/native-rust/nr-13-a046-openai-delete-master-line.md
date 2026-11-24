# NR-13/21 A046 정규 AI 한 줄 바탕쪽 삭제

기준 `618855bc452616c4fe9d2a16326cc863344f6d2e`, 준비 엔진 `14adbbf83c779371` 255패치. `OpenAI 한 줄 바탕쪽 삭제 제안…`은 Win32 ID `1644`를 사용한다. A044 `1640`과 A045 `1643`을 포함한 기존 ID를 보존했다.

현재 본문 구역이 직접 소유한 한 줄 문구와 탭·문서·리비전을 기존 typed 삭제 검토에 고정한다. N045 전송에는 고정 삭제 프롬프트와 `delete_section_master_line` 슬롯 `0`만 포함한다. 유효한 응답을 받은 뒤 별도 편집 확인창에서 구역 및 기존 문구와 `바탕쪽 문구 없음`을 표시한다. 기존 승인 큐가 대상과 원문을 다시 확인하고 typed 편집으로 적용한다.

## 재현

고정 준비 엔진과 오프라인 캐시가 있는 Windows GNU Rust 1.93.1 환경에서 실행한다. 시험 프로세스의 `USERPROFILE`, `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`는 폐기용 디렉터리로 지정한다. 합성 문서, 합성 키 및 `127.0.0.1`을 사용한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
```

Cargo가 보고한 단위 시험 실행 파일에 다음 플래그를 각각 전달한다.

```text
--exact window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a046_delete_master_line_menu --ignored --test-threads=1 --nocapture
--exact window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a045_master_line_menu --ignored --test-threads=1 --nocapture
--exact document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands --test-threads=1 --nocapture
```

## 검증 결과

Win32 시험 3개 통과, 실패 0개. HWP·HWPX에서 기존 여러 줄과 빈 바탕쪽은 요청을 시작하지 않았다. N045 취소 뒤 접속이 없었고, 응답 인자에 텍스트·구역을 추가하거나 A045 지정 도구 이름을 사용할 경우 편집 승인이 열리지 않았다. 편집 취소, 본문 리비전 변경, 같은 바이트로 연 다른 탭 활성화도 적용으로 이어지지 않았다. 두 형식의 승인 경로에서 기존 문구와 삭제 뒤 상태를 확인했고, 같은 형식의 새 사본을 다시 열어 삭제를 확인했다. 모든 시나리오의 입력 바이트를 비교했다. 메뉴 Undo 한 번으로 기존 문구를 되돌렸고 추가 Undo 이력은 없었다. A045 지정 회귀도 통과했다.

기준과 비교해 기존 번호를 유지했고 현재 메뉴 enum 121개가 고유하다. Win32 메뉴 매핑 검사는 A044 `1640`, A045 `1643`, A046 `1644`를 포함한다.

- `build/g124/a046-wire-window.log` SHA-256 `ea2afe86d0c6b79914ad0b0e8bb9819a3ba440bc20d52cb366ba3ab3f540aeef`
- `build/g124/a046-a045-regression.log` SHA-256 `a3061b8fefd3e294a865c2c5c8ce00106199c11507714fadf3b4764d7d4fad55`
- `build/g124/a046-menu-ids.log` SHA-256 `ee3a086d66768fa0d37750d95123ae57545e5c03ff983fca53ca25a41dd92713`
- 일반 기능 조합의 오프라인 `--bin` 빌드 성공. `build/g124/a046-bin-build.log` SHA-256 `722603efe39843d103d33707271aaaa3b9f95fe66b9351980a405a76b6469509`

운영 OpenAI와 전체 Cargo 검사는 미실행이다.
