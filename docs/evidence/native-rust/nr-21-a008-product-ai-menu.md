# NR-21 A008 다음 문단 스타일 AI 승인

기준 `9a0289ef6192a571bdd8819e98a48f5bea32058e`, 고정 엔진 `14adbbf83c779371`(255패치). 메뉴 `1648`은 현재 본문 문단의 스타일과 같은 문서에서 고른 다음 문단 스타일을 로컬에 고정한다. 같은 ID를 다음 스타일로 고를 수 있으며 기존 연결과 같으면 적용을 요청하지 않는다. 모호한 이름과 글자 스타일 ID는 거절한다.

동일 형식의 사본 사전 검증을 통과해야 N045 전송 동의를 진행한다. 지정 OpenAI 모델에는 고정 문구만 전송하고 슬롯 0 한 건만 받는다. 후속 편집 승인에서는 변경 전후 링크를 표시한다. 앱은 적용 시 탭, 업무, 원본, 선택과 문서 리비전을 확인하고 사본 검증을 통과한 연결만 한 번 기록한다. 기존 메뉴와 다른 명령의 전송·승인 조건을 유지한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a008-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a008_next_style_release_menu native_next_paragraph_style_enter_and_history_roundtrip synthetic_next_style win32_menu_ids_match --include-ignored --nocapture --test-threads=1
```

로그는 `build/rhwp-wrap/a008-9a0289ef-win32.log`, 메모리 기록은 `build/rhwp-wrap/a008-9a0289ef-memory.log`다. OpenAI 실제 계정이나 외부 엔드포인트는 사용하지 않는다.

최종 표적 5건이 통과했다. 양형식 정규 메뉴에서 전송 동의 취소, 편집 승인 취소, 탭 전환, 승인 메시지 재처리, 사본 재열기와 단일 Undo를 확인했다. Redo 후 실제 문단 끝 Enter로 삽입한 문단의 다음 스타일 ID를 저장 후 재열어 확인했다. 기존 합성 검사에서 업무 변경·원본 교체·모호한 이름·글자 스타일 거절도 통과했다. 메모리 기록: Available before linked tests (KiB): 5129152.

## 18b7adbd 통합 후보

기준 `18b7adbdb3f59aaf54075e89f1d0863ae8ce8844` 위에 `b37f778e93a114ba3c943e11a1a5f094ea535f98`의 A008 변경만 이식했다. 충돌한 네 파일에서 A023 1647의 전송 문구·확인·적용 분기, A035 1645·A036 1646, G086 1702와 진행 표시를 보존했다. 메뉴에는 A008 1648만 추가했다.

같은 GNU 오프라인 옵션과 타깃 캐시에서 `cargo check … --bin jueony-editor-native --test native_r10_context_boundary`를 사용했다. 위 Win32 표적 명령에 `native_openai_a023`을 더해 기존 분기를 대조했다. 로그는 `build/rhwp-wrap/a008-18b7adbd-check.log`, `build/rhwp-wrap/a008-18b7adbd-win32.log`, `build/rhwp-wrap/a008-18b7adbd-memory.log`다.

일반 --bin 및 R10 타입 검사 통과. Win32 표적 6건 통과. 양형식 A008 및 A023 정규 메뉴, ID 왕복, Enter와 승인 보호를 확인했다. 가용 2,877,632 KiB에서 링크 검사를 시작했다. A035/36 및 G086은 기준 diff·등록 대조 범위다.
