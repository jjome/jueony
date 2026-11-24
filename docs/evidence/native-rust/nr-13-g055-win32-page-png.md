# NR-13 · G055 Win32 첫 쪽 PNG 배경

기준 `bac39c9d`. 기존 최소 포트 `7d1f4ccd`를 `4458dc02`로 이관했다. 파일 메뉴 **구역 첫 쪽 PNG 배경…**(1591)은 본문 캐럿의 구역과 리비전을 잡고 기존 PNG 선택기를 연다. 선택 후 읽은 바이트의 SHA-256을 보관하고 사용자 확인 뒤 다시 읽어 같은 바이트인지 확인한다. 캐럿·리비전도 적용 직전에 다시 확인한다. 기존 그림·배경이 있는 구역, 다단 등 복합 구역, 지원하지 않는 PNG는 기존 포트에서 거절한다.

파일 접근은 고정 로컬 드라이브의 일반 파일, 최대 1 MiB로 한정한다. UNC, 비정상 경로, 재분석 지점을 거절하고 연 파일의 최종 경로를 읽기 전에 대조한다. 파일 경로나 할당한 화면 자원을 문서 밖에 저장하지 않는다. 적용 뒤 그림은 문서에 내장되며 원래 선택 파일이 없어도 저장·재열기 동작에는 영향이 없다.

엔진 렌더 트리에서 확인한 첫 쪽 배경의 색상 효과 없는 가운데 배치와 내장 PNG SHA가 포트의 제한과 일치할 때만 Direct2D로 전달한다. 본문 그림과 기존 디코더를 공유하며 배경 그림을 채움 영역에 자른 뒤 본문보다 먼저 그린다. 기존 단색·두 색 그러데이션과 인쇄 설정 경로를 보존한다. PDF는 엔진의 기존 렌더 경로를 사용한다.

검증에는 전부 합성 PNG와 저장 사본을 사용했다. 기존 실제 파일 선택기의 시험용 Shell 클라이언트와 별도 데스크톱에 연결했다. HWND 테스트에서는 다시 그리기가 성공했고 기존 Direct2D 픽셀 테스트에서 디코더·클립·캐시 회귀를 검증했다. 화면을 캡처해 새 배경의 픽셀을 비교하는 검사는 별도다.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_background_png
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_first_page_png_background -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_background_png_picker_selects -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests direct2d_blends_pixels -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
```

Rust 1.93.1 Windows GNU으로 대상 코드를 직접 `rustc` 빌드했다. 검증 로그는 `build/rhwp-wrap/g055-win32/`에 있다. 전체 Cargo 회귀와 가시 데스크톱·실사용자 프로필, 독립 한글 및 물리 인쇄기 검증은 미실행이다.

## Windows 실측

- `native_background_png_picker_selects` 통과. 격리 데스크톱에서 실제 COM 파일 선택기의 이미지 필터, 선택, 취소, 시험용 Shell 클라이언트 정리.
- `native_first_page_png_background` 통과. HWP/HWPX에서 승인 취소, 파일 교체 및 비 PNG 거절, 다단 원본 거절, SHA·Direct2D 다시 그리기, 첫 쪽과 뒤 쪽 재열기, PDF를 쪽별로 출력해 첫 쪽만 이미지 포함, Undo와 원본 파일 바이트.
- `domain-tests.exe`, `direct2d_blends_pixels`, `win32_menu_ids_match` 통과. 버전 편집 및 Undo/Redo, 픽셀과 클리핑, 메뉴 ID.
- `wrapper-tests.exe`의 `first_page_png_digest`, `parity_background_round_trip`, `gradient_preserves_first_page`, `rendered_border_obeys_scope` 통과.
