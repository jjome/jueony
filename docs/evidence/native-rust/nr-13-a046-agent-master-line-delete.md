# NR-13 A046 내부 Agent의 한 줄 바탕쪽 삭제

기준은 e1a591643c843ee4d4ec03115702c30ee8fd9ca2이다. A045의 비교와 일회용 승인 타입을 확장해 새 값 없음으로 삭제를 표현한다. 삭제 제안에는 현재 구역이 직접 소유하는 기존 한 줄 원문이 있어야 한다. 수동 포트가 지원하지 않는 복합/혼합 바탕쪽과 여러 줄은 그대로 거절한다. 승인 소비 시 소유 편집기, 문서·리비전, 본문 위치와 원문을 대조하고 기존 수동 지우기 포트를 호출한다. 확인 창은 기존 읽기 전용 전후 비교를 사용하며, 삭제 제목과 삭제 후 바탕쪽 없음 상태를 표시한다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, 확인한 255패치 준비 엔진 14adbbf83c779371 및 기존 오프라인 Cargo 캐시를 재사용한다. 전체 빌드나 새 릴리스는 실행하지 않는다. TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE은 합성 위치를 사용한다. 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
$env:JUEONY_NR23_WIN32_MACRO_TEST_CHILD = '1'
& $testExe --exact preview::tests::nr23_win32_cell_modal_cancel_approve_and_single_undo --test-threads=1 --nocapture
```

합성 HWP/HWPX에서 실제 모달 취소·승인, 별도 Preview의 승인 거절, 같은 Preview에서 다른 문서로 바꾼 뒤 거절, 이전 리비전, 여러 줄 거절, 같은 형식의 새 사본 재열기, 원본 바이트와 단일 Undo를 확인한다. 편집기 소유권은 서로 다른 Preview 인스턴스로 대조한다. 실제 탭 클릭, 복합 개체, 외부 제공자와 한글 2024는 이 검수 범위 밖이다.

오프라인 Windows 표적 빌드와 격리 시험은 종료 0. 1건 통과·0건 실패·455건 필터 제외였으며 한 시험에서 양형식을 실행했다. 실행 로그 build/g124/a046-window.log SHA-256 223299A70C86273A7017BD769A8EF6C2EA3A6C7DFE208D1980B100F107AD843E. 빌드 로그 build/g124/a046-target-build.log.
