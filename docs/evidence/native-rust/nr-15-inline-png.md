# NR-15 Windows 본문 정지 PNG 삽입 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

일반 본문의 유효한 UTF-8 위치에 정지 PNG를 글자처럼 삽입한다. HWP·HWPX에서 그림의 원본 바이트, 실제 24×16 DIP, 주변 글자 서식과 기존 그림을 확인했다. 파일 구조가 올바르지 않은 이미지, 애니메이션, 한도를 넘은 이미지와 잘못된 UTF-8 위치를 거절한다. 모델상 치수가 가능해도 실제 본문이 좁아 조판을 거절하면 그림 자산 및 두 형식 바이트를 원래 상태로 되돌린다. 래퍼 단위 21개와 통합 2개가 통과했다. [PNG 그림 계약](../../../engine/rhwp-wrap/.dosa/pictures.md) · [통합 검증](../../../engine/rhwp-wrap/tests/pictures.rs)

| 로그 | SHA-256 |
| --- | --- |
| `integration.log` | `6e9992789a931a7eed15c0e10d12a4869d0700cecd555a2459b0b09b09b9d2fd` |
| `unit.log` | `6600248f5b8dc9a7d9dc287bd1039fced05e576dac5fe20438b0afe4ce06c069` |
| `source-probe.log` | `2fc6cbc3d8fc2e85d3b902ff12fed911e37456c7a1761a251d9bbc3d15b662d7` |
| `docinfo-probe.log` | `15bd662d655934fd294e2764e4881880c32e06a97930831df43aecbb2fcdd02b` |

로그 위치는 `build/rhwp-wrap/body-png-qa`다. 앱 그림 표시·선택과 JPEG·다른 개체는 후속 범위다.
