# NR-13 A044 내부 Agent의 구역 단색 배경

기준은 f2734e6de57a2dc97aa5427df538c9be3c9c6331이다. 내부 typed 검토는 현재 본문 구역을 대상으로 기존 수동 단색 배경의 읽기와 적용 계약을 사용한다. 제안은 이전 색과 새 RGB를 포함하고, 승인 소비 시 문서 소유자·리비전·활성 본문 위치를 다시 확인한다. 적용은 기존 단색 배경 명령의 한 Undo 작업이다. 별도 매크로 또는 제공자 등록을 생성하지 않는다.

지원 범위는 수동 포트가 단일 구역의 공통 배경으로 읽고 적용할 수 있는 HWP·HWPX다. 배경이 혼합되어 수동 포트가 거절하면 제안도 거절한다. A045/A046, 외부 모델, 실제 한글 2024는 검수 범위 밖이다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, 준비 엔진 51a97fdb577378f1 및 기존 오프라인 캐시를 재사용한다. 준비 소스의 캐시 패치 253개와 기준의 추가 패치 적용을 확인했다. 총 254개 해시와 준비 스크립트로 계산한 ID는 engine 로그에 기록했다. TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE은 합성 경로로 지정한다.

고정 기준은 메뉴 ID 1637을 UserStyleShortcuts 및 ReadSelection에 중복 할당해 수정 없이 Windows 앱을 빌드할 수 없다. 시험용 작업 트리에서만 document_menu.rs의 ReadSelection 선언과 해당 테스트 매핑을 1638로 바꾼 뒤 아래 명령을 실행한다. 이 임시 변경은 A044 커밋에 포함하지 않는다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
$env:JUEONY_NR23_WIN32_MACRO_TEST_CHILD = '1'
& $testExe --exact preview::tests::nr23_win32_cell_modal_cancel_approve_and_single_undo --test-threads=1 --nocapture
```

기존 소유 모달 경로에 합성 단색 사례를 추가했다. 이전 RGB [210, 220, 230]과 새 RGB [230, 220, 210]을 비교하고, 취소·승인 버튼, 오래된 승인 거절, 새 파일로 저장 후 재열기, 한 번 Undo와 원본 바이트 보존을 확인한다.

격리 Windows 표적은 양형식에서 종료 0, 1건 통과·0건 실패·442건 필터 제외였다. build/g124/a044-window.log SHA-256 8FF753C14D4404E29C8A6B0A618E623F1A28AFFA7CAACF5E9BABB9C0E2C9B8F5. 기준 컴파일 차단은 build/g124/a044-baseline-blocker.log, 격리 빌드는 build/g124/a044-build.log, 엔진 확인은 build/g124/a044-engine.log에 있다.
