# NR-13 A023 정규 AI 머리말·꼬리말 가운데 정렬

기준 `8fd82535880dabefdc8143f2f60d16ae2f915993`. 내부 승인 `fc50f0762e912756e851e97d557b976fcd8b0007`을 충돌 없이 이식했다. 기존 메뉴 번호를 유지하고 `OpenAI 머리말·꼬리말 가운데 정렬 제안…`에 `1647`만 추가했다.

현재 구역이 직접 소유한 전체 쪽의 기본 단일 문단을 대상으로 한다. 두 슬롯에 모두 적용할 수 있을 때는 먼저 사용자가 머리말과 꼬리말 중 하나를 선택한다. N045 전송은 고정 프롬프트와 `center_header_footer_paragraph` 슬롯 `0` 스키마만 허용한다. 문구, 구역, 정렬과 문서 주소는 앱에 유지한다. 유효한 응답 이후 별도 편집 승인창에 구역, 종류, 기존 정렬과 가운데 정렬을 표시한다. 적용은 기존 내부 승인과 Undo를 사용하며 탭, 편집기·문서 소유권, 리비전, 페이지, 캐럿, 원문과 정렬을 다시 대조한다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `14adbbf83c779371` 255패치와 기존 오프라인 캐시를 사용한다. 시험 실행은 폐기용 `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, `TMP`, 합성 키와 파일, 비활성 Win32 데스크톱, `127.0.0.1`을 사용한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --test native_r10_context_boundary
```

Win32 시험 바이너리에서 `native_openai_a023_header_footer_alignment_menu`, `native_agent_candidate_menu_bounded_calls`, `native_agent_candidate_menu_winhttp_roundtrip`, `native_agent_candidate_menu_delayed_document_identity`를 각각 `--ignored --test-threads=1 --nocapture`로 실행한다. `native_openai_a035_simple_row_menu`, `native_openai_a036_simple_column_menu`, `win32_menu_ids_match_only_genuine_menu_commands`와 별도 R10 바이너리는 `--test-threads=1 --nocapture`로 실행한다.

## 검증 결과

공식 기능 조합의 오프라인 `--bin` 빌드 성공. Win32 표적 7개 통과. HWP·HWPX에서 실제 슬롯 선택, N045 취소 후 접속 없음, 정렬과 구역 주입 및 슬롯 `1` 거절, 별도 편집 취소, 오래된 탭·리비전 거절을 확인했다. 각 형식에서 머리말과 꼬리말을 각각 승인해 대상만 가운데로 바꿨다. 같은 형식 사본을 재열어 정렬과 원문을 비교했고 Undo 한 번으로 복구했다. 원본 파일 바이트를 보존했다.

enum 126개가 고유하다. `1647`만 추가됐으며 A035 `1645`, A036 `1646`, G086 `1702`와 기존 명령을 보존했다. G086 제한 호출 표적은 첫 실행에서 WinHTTP 루프백 연결 리셋 10054로 실패했고 재실행은 양형식에서 통과했다. 왕복과 지연 대상 표적도 통과했다.

- `build/g124/a023-wire-a023.log` SHA-256 `2f5cd931a2951b3ca120d223dff503ebbc083c1ae272fdcd10373c5142df343b`
- `build/g124/a023-wire-menu.log` SHA-256 `b7843b337649d850e029464804378eb675d92565a0af8f37977237dd36f2d9c5`
- `build/g124/a023-wire-a035.log` SHA-256 `9e02f23442ac33f1d60415fefe013a92d2d89bc9cc5f5d85d26a9db4fd8289a7`
- `build/g124/a023-wire-a036.log` SHA-256 `602c1e8ce1653056ccc092e7386ee6094e22e4be451ec600b18e62220e7f79fb`
- `build/g124/a023-wire-g086-retry.log` SHA-256 `355a9de69ab6c72c7de6ad14afc17476298f794731b3792d2b25ddf08a882d80`
- `build/g124/a023-bin-build.log` SHA-256 `84ae391aa197767cf9b0dc3e2d11e661f0fdf560c038e791245b5af34af0b8f7`
- R10 shim 바이너리 시험 47개 통과, 실패 0개. `build/g124/a023-r10-window.log` SHA-256 `f7848953a2e70fb0ef4b6e5fd85b00899ab44bbd49bec21676f9b6c1c031e3c1`

운영 OpenAI 계정 및 전체 Cargo 검사는 미실행이다.
