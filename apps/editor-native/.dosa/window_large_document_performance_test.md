# Windows 대형 문서 반응 및 유휴 메모리

[측정 코드](../src/window_large_document_performance_test.rs) · [짧은 문서의 창 측정](window_performance_test.md)

## 입력과 실행 조건

부모 테스트는 임시 폴더에 한국어 본문과 고유한 후반 검색어가 있는 A4 문서를 생성한다. HWP와 HWPX를 내보내고 재열기해 같은 쪽 수와 첫·마지막 문단을 확인한다. 생성·확인은 측정 프로세스 실행 전에 끝낸다. 동일한 릴리스 테스트 바이너리의 별도 자식 프로세스를 형식마다 한 번씩 순차 실행한다. 원본 두 파일은 실행 전후 바이트를 비교한다. 창 초기화는 합성 경로를 사용하고 실제 사용자 프로필과 복구 타이머의 시작 경로를 호출하지 않는다.

실제 편집기 HWND, Direct2D 그리기, 문서 열기, 본문 검색, 화면 크기 명령, 마우스 휠 및 확정 문자 `WM_CHAR`를 사용한다. 문서 열기는 합성 파일 시작 인수 파싱부터 첫 페인트까지다. 후반 쪽은 고유 본문 검색 처리부터 표시될 때까지이며 문서 끝 20%에 도달했는지 확인한다. 휠과 타자를 첫 쪽과 후반 쪽에서 각각 실행하고 페이지·스크롤 위치·문단 내용 변화를 대조한다. 시간 범위는 테스트 시계에서 HWND 페인트가 완료될 때까지다.

형식별 새 프로세스의 첫 창에서 빈 화면, 첫 쪽을 연 화면, 후반 쪽에서 두 편집을 반영한 화면을 각각 1.5초 동안 소유 창의 페인트 메시지와 함께 안정화한 뒤 Windows 메모리를 조회한다. `WorkingSetSize`에는 현재 메모리에 상주하는 작업 집합을, `PrivateUsage`에는 프로세스 전용으로 커밋된 메모리를 기록한다. 별도의 준비 1회 후 새 창 5회의 시간 표를 계산하며 이 표의 p95는 다섯 값 중 최댓값이다. 매 반복마다 독립 창 스레드를 사용하며 소멸할 때 HWND가 없어졌는지 확인한다. [Windows 메모리 카운터](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex)

## 실행

고정 Windows GNU 툴체인, 링커, 대화형 데스크톱에서 실행한다. 테스트 작업 디렉터리는 합성 파일만 저장할 `TEMP`와 `TMP`로 설정할 수 있다. 시간 임계값 없이 기능 확인에 성공할 때 결과를 기록한다.

```powershell
cargo test --release --locked --offline --jobs 2 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/performance-target `
  --features native-window-performance --bin jueony-editor-native `
  window::window_performance_test::large_document::native_large_document_baseline `
  -- --exact --ignored --nocapture --test-threads=1
```

## Windows 릴리스 결과

2026-11-24 · AMD Ryzen 5 PRO 6650H · Windows 26200.9974 · Windows x64 GNU Rust 1.93.1 · 96 DPI · 클라이언트 1034×761px. 두 형식의 A4 문서가 각각 73쪽으로 다시 열렸다. 형식별 첫 쪽과 73쪽에서 글자와 스크롤을 확인했고 창 14개가 모두 소멸했다. 두 파일은 원본 바이트를 유지했다. 부모 테스트가 파일을 생성하고 검증해 각 자식 프로세스는 준비된 파일 캐시에서 시작했다.

| 화면 경로 | HWP p50 / p95 (ms) | HWPX p50 / p95 (ms) |
| --- | ---: | ---: |
| 창 생성부터 빈 화면 | 83.950 / 94.377 | 94.370 / 106.993 |
| 열기부터 첫 쪽 | 348.818 / 395.506 | 291.290 / 299.973 |
| 첫 쪽 휠 스크롤 | 34.812 / 50.395 | 43.379 / 49.965 |
| 첫 쪽 글자 입력 | 318.314 / 331.847 | 182.164 / 266.872 |
| 본문 검색부터 73쪽 표시 | 103.036 / 131.678 | 99.800 / 117.912 |
| 73쪽 휠 스크롤 | 33.233 / 46.327 | 33.238 / 35.933 |
| 73쪽 글자 입력 | 223.069 / 266.296 | 181.211 / 216.745 |
| 창 소멸 | 22.252 / 23.242 | 22.631 / 23.684 |

| 안정화 화면 | HWP 작업 집합 / 전용 커밋 (MiB) | HWPX 작업 집합 / 전용 커밋 (MiB) |
| --- | ---: | ---: |
| 빈 창 | 66.5 / 45.4 | 49.1 / 34.7 |
| 첫 쪽을 연 뒤 | 77.3 / 56.3 | 59.3 / 45.7 |
| 두 곳 편집 후 73쪽 | 82.5 / 61.9 | 64.9 / 51.1 |

| 입력과 증거 | SHA-256 |
| --- | --- |
| 합성 HWP (32,256 B) | `2b8511c7b0c43f515108d64bfda4e16ae2297127f74f5a85f15aca1e00c2f124` |
| 합성 HWPX (29,454 B) | `b5958039f671da643b8a393eb4d2285ca26f377a05c23fa30e794bae5048ddb9` |
| 동일 릴리스 테스트 바이너리 | `899bd1fc64409397c6964c83c0069b1179e45faba85342b3e56533c5f1bf07e2` |
| `build/rhwp-wrap/large-window-performance-probe/window.log` | `f50ed21d7605868519d2e31903044ad24d4da2b916d21d04572cdd8647d41bd7` |
| `build/rhwp-wrap/large-window-performance-probe/machine.log` | `5bc2f1b2ac382bb145c490e24bab610c959d478af4f9723d787fc751f68719b5` |
