# NR-13 구역 용지·방향·여백 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

일반 가로쓰기 한 단 구역의 용지 크기·방향·여백을 1/7200인치 단위로 읽고 변경한다. 기본 A4는 59,528×84,186이고 가로 방향은 배치 치수를 회전한다. 두 형식에서 사용자 용지 재열기·재편집, 이웃 구역의 배치와 PNG 자산, 조판 실패 시 두 형식의 기존 바이트 복원을 확인했다. 래퍼 단위 12개와 통합 2개가 통과했다. 복합 구역과 원본 BodyText를 재현할 수 없는 HWP는 변경을 거절한다. [구역 용지 계약](../../../engine/rhwp-wrap/.dosa/page_setup.md) · [통합 검증](../../../engine/rhwp-wrap/tests/page_setup.rs)

| 로그 | SHA-256 |
| --- | --- |
| `integration.log` | `073af0db5da4ec7ec21ac641372c3cc1659f63bd952f953548db40231da29c18` |
| `unit.log` | `bbd0aea4c179e809e8b93ac04440485f0feddfcfe0430d13dd3023bd8aa70792` |
| `source-probe.log` | `6b162f0f00c431c2a62eb83091cbf772f954787e15669b24f10eb7666f1f79d5` |

로그 위치는 `build/rhwp-wrap/paper-setup-qa`다. 앱 용지 설정과 한글 비교는 후속 범위다.
