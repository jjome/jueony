# NR-13 A045 내부 Agent 바탕쪽 텍스트 지정

기준 19bc92f5a0757d930ac28a30929de3b812d4edd5. 준비 엔진 ID 14adbbf83c779371의 255개 패치 목록을 고정하고, 이전 준비 소스에 추가된 G042 패치를 적용했다. Windows GNU Rust 1.93.1, LLVM-MinGW, 오프라인 Cargo 캐시와 합성 프로필을 쓴다.

수동 한 줄 바탕쪽 포트로 현재 구역의 이전 값을 읽고, 새 한 줄을 타입이 있는 검토와 일회용 승인으로 전달한다. 승인 소비는 편집기 소유자, 현재 문서와 리비전, 본문 위치와 이전 텍스트를 다시 대조한다. 빈 문자열, 제어 문자, 4,000 스칼라 초과를 요청에서 거절한다. 수동 포트가 지원하는 한 줄·공통 바탕쪽만 사용하며, 복합 개체와 A046 삭제·실제 제공자 연결은 범위 밖이다.

## 재현

```powershell
cargo check --all-targets --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
$env:JUEONY_NR23_WIN32_MACRO_TEST_CHILD = '1'
& $testExe --exact preview::tests::nr23_win32_cell_modal_cancel_approve_and_single_undo --test-threads=1 --nocapture
```

실행 전에 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE을 합성 위치로 지정한다. 두 번째 명령이 보고한 바이너리 경로를 사용한다. 표적은 기존 소유 확인 창을 사용하며, 합성 HWP/HWPX 결과를 비교한다. 다른 탭의 편집기 소유권은 별도 Preview를 사용해 검사한다.

수정 전 일반 all-targets 검사는 준비 엔진 의존성 확인 단계에서 로그 진행이 오래 멈춰 종료했다. 해당 기준 앱의 all-targets 통과와 메뉴 중복 여부는 그 검사로 판정하지 못했다. 로그는 build/g124/a045-baseline-check.log다. 엔진 ID와 패치 개수는 build/g124/a045-engine.log에 있다.

검증된 준비 소스 2,117개를 독립 사본과 대조했다. 기록 build/g124/a045-engine-verify.log. 메뉴 파일 수정 없이 Windows 표적 빌드 종료 0. 실행은 HWP·HWPX 양쪽에서 1건 통과·0건 실패·447건 필터 제외. 이전/새 텍스트, 취소·승인, 다른 Preview와 같은 Preview의 문서 교체, 이전 리비전, 새 사본 재열기, 원본 및 단일 Undo를 확인했다. 실제 탭 클릭 대신 별도 Preview로 소유권을 대조했다. build/g124/a045-window.log SHA-256 CA397F89F1CF0C2EE273E5FD961603882B801A85C918A2A12CDCEC1FF2E561B7.
