# NR-13 G061 · 원본 용지 유지 붙이기 메뉴

기준 후보는 `1fb332eb9f7654ec062155eec3fe5f526a541718`이다. 편집 메뉴 ID 1668, **원본 용지 유지 붙이기 (앱 전용)**를 사용한다. 원본 탭에서 기존 **현재 쪽 본문 텍스트 복사 (앱 전용)**로 완결 본문을 기억한다. 같은 형식의 다른 탭으로 이동해 대상 중간 쪽에 선택 없이 본문 캐럿을 놓고 새 명령을 실행한다. 확인창은 양쪽 탭의 이름과 쪽 번호, 원본 문단을 표시한다. 기존 텍스트 삽입과 굵기 삽입은 같은 탭에서 계속 사용할 수 있다.

승인 전과 OK 직후에 원본 탭이 창의 문서 탭 세션에 남아 있는지 확인한다. 대상 탭, 클립보드 항목, 표시 쪽, 캐럿과 두 편집 호스트의 문서 및 리비전이 고정된다. 독립 호스트에서 동일한 문서 번호가 생겨도 승인 소유가 다르면 거절한다. 성공한 경우에만 대상 편집 기록과 화면을 갱신한다.

기존 Windows GNU 256패치 엔진의 전용 캐시를 재사용했다. GUI 기본 명령과 격리 테스트의 형 검사에는 `rustc --emit=metadata`를 사용했다. HWND 하니스는 실제 메뉴 ID 확인, 취소, 승인 직전 탭·캐럿 변경, 합성 양형식 저장·재열기, 단일 Undo와 입력 바이트 보존을 포함한다.

```powershell
# 독립 편집 호스트의 실실행 표적
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --test native_body_page_text_copy different_paper_body_page_

# 격리 HWND 형 검사
cargo check --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --tests --features native-isolated-desktop-tests,model-loopback-tests

# 빌드 순번 확보 뒤 해당 HWND 시험만 실행
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests `
  original_paper_paste_menu_binds_two_open_tabs -- --test-threads=1
```

실제 로컬 스크립트 및 로그는 `build/g061-paper-copy`의 `check-gui.ps1`, `check-hwnd.ps1`, `verify-tabs-domain.ps1`, `gui-check.log`, `hwnd-check-final.log`, `tabs-domain.log`다. 정규 GUI 또는 HWND 테스트 전체 링크와 실제 HWND 실행은 공유 빌드 순번을 위해 보류했다.

기본 GUI와 두 테스트 기능을 켠 HWND 하니스의 형 검사가 각각 통과했다. 양형식 도메인 표적 2개가 통과했다(5.46초). 같은 문서 ID를 가진 다른 호스트, 오래된 원본 개정, 대상 단일 Undo 및 원본 본문 보존을 확인했다.
