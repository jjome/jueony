# NR-13 G063 · 두 문단 HWPX Win32 메뉴 검증

기준 `f2e8e6d9`. 공식 준비 엔진 `2d33cc40da36477e` 256패치와 기존 오프라인 캐시를 재사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 제품 코드는 그대로다.

격리 Windows 데스크톱에서 실제 HWND 및 편집 메뉴 등록을 확인했다. 명령 1622는 일반 쪽 본문 텍스트 붙여넣기다. PNG 캡처가 1622의 입력으로 쓰이지 않았으며, 별도 일반 본문 시료에서 1622 승인과 Undo가 통과했다. G063은 1627로 원본을 캡처하고 1628로 별도 승인창을 열었다.

합성 업무 두 개와 HWPX 탭으로 검증했다. 같은 업무·용지인 대상에 승인하면 3→4쪽, 리비전 한 번을 기록했다. 저장·재열기 후 새 쪽의 두 문단과 PNG 바이트·크기·위치·소유자, 기존 세 쪽이 일치했다. 한 Undo로 대상의 원래 HWPX 바이트를 복원했다. 원본 파일 SHA-256과 대상 원본 파일 바이트가 유지됐다.

다른 업무와 다른 용지, 승인 취소, 승인 도중 캐럿 이동 및 탭 전환에서는 붙여넣지 않았다. 정상 탭 명령은 활성 모달에서 차단되므로, 탭이 실제로 달라진 뒤 승인하는 방어 경로만 테스트 전용 헬퍼로 주입했다. 테스트 합성 파일·프로필 외 입력은 사용하지 않았다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --features native-isolated-desktop-tests --bin jueony-editor-native `
  native_rowless_hwpx_png_page_cross_tab_menu -- --test-threads=1 --nocapture
```

Windows GNU 표적 결과 1개 통과, 실패 0, 실행 2.63초. 전체 스위트와 외부 한글 검증은 미실행이다. 원시 로그는 `build/g063-spacing/rowless-hwnd.log`다.
