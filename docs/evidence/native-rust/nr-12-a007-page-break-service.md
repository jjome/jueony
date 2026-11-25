# NR-12 A007 쪽 나눔 단독 편집 서비스

기준은 `779477c3`이다. 표 속성 UI 또는 Agent가 별도 대상 확인을 마친 후 호출할 진입점은 `Jueony::set_table_page_break(version, table, page_break)`다. 호출자는 확인 당시 문서 개정과 본문 표 주소를 전달한다. 편집 서비스는 오래된 개정을 거절하고, 같은 값이면 개정과 Undo 이력을 유지한다. 변경은 기존 Undo 트랜잭션을 거쳐 한 번 기록한다. 어댑터가 기존 `rhwp-wrap::Document::set_table_page_break`를 호출해 현재 제목 행 수와 반복 설정을 그대로 사용한다.

합성 회귀 `apps/editor-native/tests/native_table_page_break.rs`는 HWP와 HWPX의 동일 값 무변경, 변경 후 오래된 개정 거절, 한 번의 Undo/Redo, 원본 바이트 보존, 사본 재열기 및 제목 행·반복·셀 텍스트를 확인한다.

Windows GNU와 준비 엔진 `2d33cc40da36477e`(256 패치)를 사용한다. 빌드 및 프로필은 작업트리의 `build/rhwp-wrap/a007-page-break`에 있다. 편집기 전체 링크를 피하기 위해 회귀의 본문을 그대로 작은 example에서 실행한다. 재현할 때 테스트 소스를 `apps/editor-native/examples/a007_page_break_service_probe.rs`에 임시 복사하고 `#[test]`를 제거한 뒤 시험 함수명을 `main`으로 바꾼다.

```powershell
cargo run --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a007-page-break/target --example a007_page_break_service_probe
```

이 범위의 호출 계약은 문서 버전과 표 주소의 검증을 포함한다. 활성 탭, 화면 선택, 승인 상태는 호출 UI 또는 Agent가 확인해야 한다. Win32 메뉴나 모델 배선은 이 변경에 포함하지 않는다.

합성 Windows 서비스 표적 HWP/HWPX 모두 통과, 종료 0. 로그 build/rhwp-wrap/a007-page-break/service-probe.log, SHA-256 71fc19d1d4f970e62d79e182b70eed1a721d9c7a3ca6d2a9a727891d21dbaa3e.
