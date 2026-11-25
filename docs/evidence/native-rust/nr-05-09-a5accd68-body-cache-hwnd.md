# NR-05/09 작업 12 · 본문 캐시의 HWND 회귀

기준 `a5accd6818c1192a895b07d2a7edf018080821b1`, 제품 후보 `77890411fbc53a6ccb3d86e4442904a0b35adac9`, 선행 표적 근거 `92ac77b0cac8895289290b31f46dd9d333c6f957`. 후보의 `render.rs`, `render/`, `page.rs`, `text_store.rs`를 변경 없이 사용했다. 나머지 편집기와 엔진은 기존 Windows GNU 릴리스 의존성을 읽기 전용으로 사용했다. 편집기 RLIB SHA-256 `4d1e61915325f48bae10e69d030dba4313798a7c43fab9088e5569bb369159ae`. Rust 1.93.1, 기존 LLVM-MinGW에서 렌더 모듈만 링크했고 직전 가용 물리 메모리는 4,625,707,008바이트였다. 앱 전체 및 엔진을 새로 빌드하지 않았다.

기존 비활성 데스크톱 실행기의 `JueonyDesktopRun`과 전용 폐기 프로필을 사용했다. 실제 HWND 시험 두 건 모두 종료 코드 0이었다.

| 시험 | 관측 결과 |
| --- | --- |
| `native_window_scrolling_reuses_formats_across_frames_and_refreshes_zoom_and_carets` | DPI 96·144의 여덟 스크롤 페인트에서 본문 레이아웃 생성 횟수 가드와 매 프레임 캐럿 좌표 일치. 배율 변경 시 새 레이아웃, 타깃 재생성 시 새 레이아웃과 직전 화면 캐럿 좌표 유지. |
| `d2d_target_loss_recreates_the_window_target_and_repaints_the_same_document` | 주입한 HRESULT `0x8899000c` 뒤 실제 HWND 렌더 타깃을 재생성하고 다시 그렸다. 960×730px, DPI 144, 배율 115%에서 픽셀 표본 2,902개가 일치했다. |

타이밍은 분석하지 않았다. 실제 정규 앱에서 양형식 문서를 열어 Undo 및 IME를 검증하는 범위는 남았다.

검수 경로는 `build/rhwp-wrap/nr09-dwrite-hwnd`다. 로컬 `Build-Render.ps1`은 세 모듈만 등록한 테스트 루트를 만들고, 릴리스 캐시의 의존 Git 작업트리를 건드리지 않은 채 Cargo fingerprint로 직접 의존성 RLIB를 선택한다. `rustc --test --cfg 'feature="native-isolated-desktop-tests"'`를 실행한다. `render-tests.exe`를 비활성 데스크톱에서 위 시험 이름으로 `--exact --test-threads=1 --nocapture` 실행한다. 첫 경로는 `render::text_formats::tests::`, 둘째는 `render::target_loss_test::` 뒤에 시험 이름을 붙인다.

| 파일 | SHA-256 |
| --- | --- |
| `render-tests.exe` | `6c8f4008a9b018d0a221bf90bf1b10fe14ad4216d0845922a47df8bf5a03d46b` |
| 스크롤 시험 로그 | `36e20211d0e41bc71ec51eb50c04901a5cfa60f58868593f1d123a3523750380` |
| 타깃 손실 시험 로그 | `48c3fd523b2570ab1a9143ed87ff86a443baf5c28002f4a805b215fb269d89c6` |
