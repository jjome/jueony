# NR-21 A003 정규 Win32 AI 선택 교체

기준은 로컬 main의 `f2e8e6d9dbdd81259ceb7ce333f8d41419aa8f0a`다. 준비 엔진 `2d33cc40da36477e`의 패치 256개를 기준 작업트리와 SHA-256으로 대조했다. 기존 Windows GNU Cargo 캐시를 전용 작업트리의 무시 경로로 복사했다.

정규 **선택 본문 수정 제안** 메뉴를 격리 Win32 창의 메뉴에서 찾고 동일한 `WM_COMMAND`를 보낸다. 합성 승인 창에서 전송과 편집을 각각 결정한다. 전송 승인 케이스는 WinHTTP가 로컬 loopback으로 보낸 선택 문자열과 `replace_body_text`를 검사하고 모의 슬롯 0 응답을 반환한다. 적용은 실제 창의 대기열에 올라온 편집 메시지로 실행한다. 기존 메뉴 번호와 제품 로직은 그대로다.

합성 문단 `ABC한🧩DE`는 가운데 구간만 굵게/기울임이다. HWP·HWPX 각각에서 같은 구간 내부의 `한🧩`을 `나` 또는 `나🧪라`로 교체한다. 적용 전에는 선택·본문·리비전을 확인한다. 적용 후 각 글자의 모양을 같은 형식 사본을 재열어 대조하고 원본 파일의 바이트와 한 번의 Undo를 확인한다. 선택을 서식 경계에서 시작한 경우는 편집 승인 전에 거절되어야 한다. 전송을 취소하면 loopback 연결이 없어야 하며, 편집 취소와 경계 거절 모두 대기 편집 메시지 및 Undo 항목이 없어야 한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a003-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a003_variable_length_menu --include-ignored --nocapture --test-threads=1
```

격리 Windows에서 표적 1건 통과, 실패 0건. HWP와 HWPX의 각 5개 시나리오가 모두 완료됐다. Cargo 시작 전 가용 메모리는 2,389,500 KiB였다.

실행 로그는 `build/rhwp-wrap/a003-win32.log`에 보관한다. 로그 SHA-256은 6c5cd8162dcd9a41bc2ef24b773a6c23050b63e6e649b77d0775fd0d2786078e 이다. 실제 외부 공급자, 정규 릴리스 빌드와 전체 테스트는 이 검증 범위 밖이다. RTL 저장 문단 모양의 비교는 [기존 도메인 검증](nr-21-a003-variable-length-character-shape.md)에 있다.
