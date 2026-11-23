# NR-09 Windows 릴리스 문서 경로 기준

2026-11-23 · Windows 빌드 26200.9974 · Ryzen 5 PRO 6650H · Windows x64 GNU Rust 1.93.1

[NR-08 비교용 문서](nr-08-authoring-case.md)의 A4 2쪽을 사용했다. 같은 형식 안에서 최초 3회는 준비 단계로 제외하고, 30회마다 편집기 세션을 새로 만들어 측정했다. OS 파일 캐시가 데워진 상태이며 다른 네이티브 작업의 백그라운드 실행은 유지했다. 실행 중 원본 HWP·HWPX 해시가 바뀌지 않았다. [측정 코드](../../../apps/editor-native/examples/editor_baseline.rs)

| 측정 경로 | HWP p50 | HWP p95 | HWPX p50 | HWPX p95 |
| --- | ---: | ---: | ---: | ---: |
| 새 문서와 첫 쪽 배치 | 9.370 ms | 33.237 ms | 10.320 ms | 13.585 ms |
| 파일 열기와 첫 쪽 배치 | 21.174 ms | 37.676 ms | 22.515 ms | 48.569 ms |
| 한 글자 편집과 첫 쪽 다시 배치 | 16.501 ms | 20.926 ms | 17.316 ms | 30.343 ms |
| 둘째 쪽 배치 요청 | 6.542 ms | 13.529 ms | 7.954 ms | 10.207 ms |

고정 rhwp 소스와 Windows GNU 링커 설정에서 `cargo build --release --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --example editor_baseline`으로 예제를 빌드했다. 예제에는 두 쪽 이상의 문서 경로를 하나 전달한다. 최소·최대값과 근접 순위 방식의 분위수를 CSV로 출력한다.

| 입력·로그 | SHA-256 |
| --- | --- |
| `authoring-case.hwp` (15,360 B) | `5476891c370d5b7a19d6f7139785d6492813eab918d27f30f85db52008187dc8` |
| `authoring-case.hwpx` (9,271 B) | `747d1e1a343b9bf3c2d67cbdcae8601d7fab0ded62857e99802ec0afc5e5cd65` |
| `performance-hwp.log` | `b35ae3e3a0e38bb97c975b14ffe2fda852314f69b36c401306d4f8b39e6b3dd0` |
| `performance-hwpx.log` | `45370ba6c7cc3e6d047bc1b9d91f2f895a568d35d668798580c548a80858156f` |

실제 창의 첫 프레임, 화면 입력 지연, 스크롤과 유휴 메모리, 대형 문서, 한글 2024와 레거시 배포 빌드의 비교는 이후에 측정한다.
