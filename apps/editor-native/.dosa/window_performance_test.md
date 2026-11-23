# 실제 Windows 편집기 창 반응 측정

이 문서는 [opt-in Windows 창 측정](../src/window_performance_test.rs)에 대응한다. 기존 [Windows 릴리스 문서 경로 기준](../../../docs/evidence/native-rust/nr-09-release-baseline.md)에 실제 HWND와 화면 다시 그리기 경로를 추가한다.

별도 [대형 문서 반응 및 유휴 메모리](window_large_document_performance_test.md) 검사에서 60~200쪽 합성 문서의 첫 쪽과 후반 쪽을 다룬다.

## 측정 조건

- 한 Windows 테스트 프로세스의 같은 스레드에서 준비 반복 3회와 측정 반복 30회를 실행한다. 반복마다 빈 창, HWP용 창, HWPX용 창을 새로 만들고 각각 파괴한다. 제목과 한국어 본문 52문단을 가진 동일한 A4 파일을 두 형식으로 임시 폴더에 한 번 생성하므로 파일 캐시는 준비된다.
- 각 창의 DPI와 클라이언트 픽셀 크기, CPU 식별자와 논리 프로세서 수, 빌드 구성, 파일 크기와 SHA-256을 기록한다. 독립 실행 로그는 CPU 모델, Windows 빌드와 Rust 도구 버전을 덧붙인다.
- 최초 빈 창은 `Window::create` 전부터 HWND 생성, 고정 위치와 크기로 배치 및 첫 Direct2D 페인트 완료까지 측정한다. 해당 HWND로 합성 `WM_CHAR` 4개 UTF-16 단위를 보낸 시점부터 반환과 다시 그리기까지 각각 측정한다.
- HWP·HWPX마다 별도 빈 창이 준비된 시점부터 시작 인수 검증, 실제 문서 열기와 첫 쪽 페인트 완료를 측정한다. 실제 크기 화면에서 마우스 휠 스크롤 및 Control-휠 줌을 전송하고 새 페인트 완료까지 측정한다.
- 파괴는 소유 창을 해제할 때부터 창과 렌더러의 해제가 끝날 때까지다. HWND가 사라졌는지와 해당 테스트 스레드의 종료 메시지를 확인한다. 입력 원문, 첫 쪽, 스크롤·줌 변화와 합성 파일 바이트도 확인한다.
- 시간은 `Instant`의 경과 밀리초이며 최솟값, 근접 순위 p50·p95, 최댓값을 출력한다. 후속 페인트는 편집기 창의 갱신 영역을 설정하고 동일한 HWND의 Win32 페인트 처리기로 전달한다. 물리 입력, DWM 표시 주기, 실제 앱 프로필/복구, OS 프로세스 시작, 유휴 메모리 및 한글 2024·레거시와의 비교는 다른 측정 조건이다. [Windows 갱신 영역](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-redrawwindow)

## 실행

편집기 창 모듈에 테스트 전용 자식 모듈로 등록한다. 고정 Windows GNU 환경과 인터랙티브 데스크톱에서 다음 필터를 사용할 수 있다. 테스트 합격 판정은 기능적 확인을 사용한다.

```powershell
cargo test --release --locked --offline --features native-window-performance --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native window::window_performance_test::native_window_response_baseline -- --ignored --nocapture --test-threads=1
```

## Windows 최적화 빌드 측정

2026-11-24 · Ryzen 5 PRO 6650H · Windows 26200.9974 · Windows x64 GNU Rust 1.93.1 · 96 DPI · 클라이언트 1034×761 px. A4 합성 2쪽 문서에서 창 99개의 파괴와 두 원본의 바이트 보존을 확인했다.

| 측정 | p50 (ms) | p95 (ms) |
| --- | ---: | ---: |
| 창 생성부터 빈 첫 프레임 | 74.776 | 86.952 |
| 합성 문자 4단위부터 페인트 | 80.767 | 91.270 |
| HWP 열기부터 첫 쪽 페인트 | 64.223 | 76.957 |
| HWPX 열기부터 첫 쪽 페인트 | 62.001 | 75.783 |
| HWP 휠 스크롤 | 47.149 | 50.992 |
| HWPX 휠 스크롤 | 45.430 | 51.178 |
| HWP Control-휠 줌 | 44.956 | 50.418 |
| HWPX Control-휠 줌 | 42.825 | 51.029 |
| 빈 창 파괴 | 16.570 | 23.956 |

등록된 앱 테스트에서 같은 조건으로 재측정했다. 빈 첫 프레임 p50/p95 76.303/89.549 ms, 확정 문자 4단위부터 그리기 79.228/88.060 ms, HWP 열기부터 첫 쪽 63.108/71.557 ms, HWPX 59.850/74.866 ms였다. 창 99개 소멸과 파일 보존을 재확인했다. `build/rhwp-wrap/test-editor-window-performance-registered.log` SHA-256은 `2940ba73fbadd043f4adc998c672878e7d9492ba6c70dbe4051f158fb9a5b6fb`다. 독립 실행의 `build/rhwp-wrap/window-performance-probe/release-window.log`는 `2fe2c964007ac196231e3e5400922f530ef33667199e757e203a3fb7b597e5b9`다.
