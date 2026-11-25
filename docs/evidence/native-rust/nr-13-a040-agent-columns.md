# NR-13 A040 구역 단 설정 승인

기준 `b031e774`. Win32 모델 메뉴 1690에서 현재 본문 캐럿의 구역을 표시하고 사용자가 동일 너비 단 수와 간격(HWPUNIT)을 로컬에서 선택한다. 기존 수동 단 설정 입력 검증과 rhwp-wrap의 구역별 단 설정·Undo 포트를 사용한다. 1단의 간격은 0이어야 하며, 불균등·복합 단과 지원 밖 본문은 기존 포트 범위를 따른다. 변경 없는 요청도 전송 전에 종료한다.

같은 형식의 사본을 적용·저장·재열어 설정을 확인한 뒤 기존 공급자 동의를 표시한다. R10 `set_columns`는 고정 프롬프트와 엄격한 슬롯 0만 사용한다. 본문, 정확한 대상, 단 수, 간격은 로컬에 남는다. 별도 편집 승인에서 구역·쪽·전후 단 수·간격을 보여 주며, 적용 전 문서 소유자·탭·버전·캐럿·쪽·원래 설정·원본 파일과 공통 편집 잠금을 다시 확인한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a040_section_columns -- --test-threads=1 --nocapture
```

정확한 등록 변경은 `document_menu.rs`, `window.rs`, `model_job.rs`, `model_session.rs`, `agent_edit_controller.rs`, `model_runtime/openai_bookmark.rs` 및 `preview.rs`에 있다. 새 입력·검토·시험은 별도 모듈에 있다. 정식 공급자 및 독립 한컴 한글은 시험 범위 밖이다.

## Windows 실행 결과

Windows GNU Rust 1.93.1과 기존 준비 엔진 2d33cc40da36477e를 사용했다. 무시 경로의 소스 사본에서 A040 외 시험 등록만 제외했다. 첫 링크는 메모리 가드 125로 종료했고, 가용 메모리 회복 후 링크와 HWND 시험은 모두 종료 0이었다. HWP·HWPX 각각 로컬 취소, 잘못된 로컬 간격, 모델 필드 주입, 편집 취소, 늦은 캐럿 이동, 편집 잠금, 원본 파일 교체, 1→2단 및 2→1단의 9개 시나리오를 통과했다. 두 성공 방향에서 승인 표시, 새 파일 재열기, 본문·이웃 구역의 용지·단 설정 보존과 한 번 Undo를 확인했다.

원시 로그는 build/nr13-a040-agent/hwnd.log 이며 SHA-256은 5bd5313cb04ec216b3abfc82cae2b76792aaa6ed43ba74d913cecae8a59f7256 이다. 링크 재시도 로그는 build/nr13-a040-agent/link-retry.log 이다.
