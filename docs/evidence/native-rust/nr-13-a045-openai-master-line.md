# NR-13/21 A045 정규 AI 한 줄 바탕쪽

기준 `adf39eb1a6076da59bfabb4482124cc3417e9352`, 고정 엔진 `14adbbf83c779371` 255패치. `OpenAI 한 줄 바탕쪽 제안…`의 Win32 명령 번호는 `1643`이다.

앱이 현재 본문 구역과 기존 바탕쪽 문구를 읽고 사용자가 입력한 한 줄을 로컬 검토에 고정한다. N045에서는 고정 문구와 슬롯 `0`만 전송한다. 모델 응답에 텍스트나 구역을 넣으면 엄격한 스키마에서 거절한다. 유효한 응답을 받은 뒤 별도 편집 확인창이 구역과 전후 문구를 표시한다. 확인창을 띄우기 전과 편집 작업 큐가 적용하기 전에 탭, 문서 소유권, 리비전, 본문 위치와 기존 바탕쪽을 확인한다. 기존 typed 편집과 Undo 경로를 사용한다.

## 재현

고정 준비 엔진과 오프라인 캐시가 있는 Windows GNU Rust 1.93.1 환경에서 실행한다. 시험 프로세스의 `USERPROFILE`, `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`는 폐기용 디렉터리로 지정한다. 합성 키, 합성 문서와 `127.0.0.1`만 사용한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
```

Cargo가 보고한 단위 시험 실행 파일에 다음 필터를 각각 전달한다.

```text
--exact window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a045_master_line_menu --ignored --test-threads=1 --nocapture
--exact document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands --test-threads=1 --nocapture
```

일반 `--bin` 오프라인 빌드 성공. `build/g124/a045-bin-build.log` SHA-256 `5a3bbeddaa47b5f61d6042ebd9988ad27686044c517c68631780dcfa9061231b`. 소스 검사에서 119개의 메뉴 열거형 ID가 고유하고 기준의 모든 항목 이름과 번호가 보존됨을 확인했다. `1643`은 열거형과 검수 매핑에서 동일하다.

최종 `1643` Win32 시험 2개 통과, 실패 0개. HWP·HWPX 각각에서 기존 여러 줄 바탕쪽 보호, 입력 줄 구분자 거절, N045 취소 후 접속 없음, 추가 문구·구역 인자 거절, 편집 취소, 리비전 변경, 동일 바이트의 다른 탭 거절을 검증했다. 편집 확인창은 `LOCAL_OLD_바탕쪽`과 `LOCAL_NEW_바탕쪽`을 표시했고 두 값은 요청 본문에 없었다. 한 리비전만 증가했으며 같은 형식의 새 사본을 다시 열어 새 문구를 확인했다. 메뉴 Undo 한 번으로 이전 문구를 복구했고 추가 Undo 이력이 없었다. 시험에 사용한 원래 파일은 바이트 비교를 통과했다.

- `build/g124/a045-wire-window.log` SHA-256 `dc0b72ccb16ee5cac7b990059025fcc0d37b820d279d42b96871cd93818dcb7e`
- `build/g124/a045-menu-ids.log` SHA-256 `c1082b43fa7942f31ca8087c2b540c5ef89d1bdec165067753e2acaba0b17e6b`

운영 OpenAI, 전체 Cargo 검사와 암호화 문서 열기는 미실행이다.
