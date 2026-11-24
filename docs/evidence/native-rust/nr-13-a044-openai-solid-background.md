# NR-13/21 A044 정규 AI 단색 쪽 배경

기준 커밋 `e1215f1b72e100fa6677de0ab4aef1b80f7cea6d`. 고정 엔진은 255패치 `14adbbf83c779371`이다. AI 메뉴의 `AI 구역 단색 배경`은 미사용 명령 ID `1640`에 연결했다.

앱에서 현재 본문 구역과 `#RRGGBB`를 선택한다. N045 전송 검토에서 승인한 고정 프롬프트와 슬롯 `0` 스키마를 OpenAI Responses에 보낸다. 구역, RGB, 문서 경로와 본문은 로컬에 유지한다. 응답 수신 후 편집 확인창이 같은 구역의 기존 색과 제안 색을 대조한다. 별도 편집 승인 후 로컬 작업 큐에서 탭, 문서, 리비전, 위치와 기존 배경을 다시 확인해 적용한다. 적용은 기존 typed 편집과 실행 취소 경로를 사용한다.

## 재현

고정 엔진 준비본과 오프라인 캐시가 있는 Windows GNU Rust 1.93.1 환경에서 실행한다. 테스트 프로세스의 `USERPROFILE`, `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`는 폐기용 디렉터리로 지정한다. 시험은 합성 키, 합성 문서와 `127.0.0.1`만 사용한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

Cargo가 보고한 단위 시험 실행 파일에 다음 플래그를 전달한다.

```text
--exact window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a044_solid_background_menu --ignored --test-threads=1 --nocapture
```

## 검증 결과

Windows 표적 오프라인 빌드 성공. 격리 Win32 시험 1개 통과, 실패 0개. HWP와 HWPX 각각에서 전송 취소 시 접속 없음, 응답에 RGB·구역을 덧붙인 경우의 거절, 편집 취소, 본문 리비전 변경, 동일 바이트 문서 탭 활성화, 편집 승인과 적용을 확인했다. 전송 검토 통과 시 고정 프롬프트와 단일 슬롯 스키마를 검사했다. 편집 검토는 `#112233`과 `#AABBCC`를 표시했다. 적용은 한 리비전을 만들었고 같은 형식으로 저장한 합성 사본에서 새 색을 다시 읽었다. 메뉴 실행 취소 한 번으로 기존 색을 복구했고 추가 Undo 이력은 없었다. 모든 시나리오에서 입력 파일 바이트를 비교했다.

로그 `build/g124/a044-wire-window.log`, SHA-256 `04de3dffea4d81d05a4aea8d79cedce0a9cb0c560fbb30d9e59113fef0fefd0a`. 운영 OpenAI 서비스와 계정, 전체 Cargo 검사는 미실행이다.
