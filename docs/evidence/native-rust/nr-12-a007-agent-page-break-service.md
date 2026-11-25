# NR-12 A007 Agent 쪽 나눔 서비스 통일

기준은 `d1f1b6a9`다. 기존 Agent 확인은 변경 전 표 설정을 비교와 대상 검증에 사용하고 제안 값으로는 쪽 나눔 모드 하나만 보관한다. 사전 검사의 동일 형식 사본에서 제목 행·반복·쪽 나눔이 원래 값과 일치하는지 확인한다. 사전 검사와 승인 적용은 둘 다 `Jueony::set_table_page_break`를 호출한다. 검토 취소, 편집기·탭·선택·리비전·원본 보호 및 적용 전 재열기 검사는 기존 경로를 사용한다.

Windows GNU와 준비 엔진 `2d33cc40da36477e`(256 패치)를 사용한다. 로컬 표적은 실제 Agent 모듈과 공유 검증·소유 봉인 함수의 소스를 작은 example에 묶어 실행한다. HWP/HWPX 각각의 검사에서 취소, 다른 탭과 오래된 승인 거절, 제목 설정 유지, 동일 형식 사본 재열기, 디스크 원본과 한 번의 Undo를 대조한다. 워크트리의 `build/rhwp-wrap/a007-page-break/a007_agent_service_probe.rs`를 `apps/editor-native/examples`에 복사해 아래 명령으로 재현한다.

```powershell
cargo run --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a007-page-break/target --example a007_agent_service_probe
```

기존 Win32 채팅/승인 타이머와 합성 루프백 회귀 소스는 유지했다. 이번 차수에는 실제 GUI 모달과 제공자 호출, 전체 앱 링크를 수행하지 않는다.

- 양형식 Agent 표적 실행 종료 0. 로그 "build/rhwp-wrap/a007-page-break/agent-service-probe.log", SHA-256 6989339459539ae6bc0d596b188d22fa3059942655da1b733b5d8003f795d20d.
- 같은 Cargo 공통 옵션으로 check --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests 종료 0. 로그 "build/rhwp-wrap/a007-page-break/agent-service-tests.log", SHA-256 763e674c34f23919220c90b75079e610088987b387d0a01f318c7c8d53990cb7.
