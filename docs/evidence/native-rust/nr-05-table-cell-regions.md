# NR-05 직속 표 셀의 페이지 표시 영역

2026-11-23 · Windows x64 GNU · 엔진 `1bf746d86ab660f6`

고정 rhwp를 연결한 래퍼에서 단위 검사 4개와 공개 표 영역 검사 2개가 통과했다. 문서에 다른 두 표를 배치한 뒤 HWP·HWPX로 왕복하고, 각 표의 `(0, 0)` 셀이 해당 표 주소의 좌표에 연결되는지 확인했다. 병합 별칭과 중첩 영역은 일반 직속 셀 클릭 결과에서 제외한다. 잘못된 범위에서 보존되는 바이트와 빈 범위에서 생성되는 영역 수를 확인했다.

`build/rhwp-wrap/table-regions-qa`의 `unit.log` SHA-256은 `51cab5643bdebc97f6484105816b41727ca5d59595dcf0c95e34dc7686bfd1b8`이고, `integration.log` SHA-256은 `ec39f89d4772e7faadf901869a01c0a8b03e06c05ad3cdb8558d686fffd6801c`이다. Windows 창에서의 마우스 좌표와 셀 전환은 후속 연결이다. [표 영역 검증](../../../engine/rhwp-wrap/tests/table_regions.rs)

Jueony 공개 `DocumentPage`에서 2×2 표의 셀 영역 네 개를 얻고, 첫 셀의 중앙을 지정했을 때 해당 표 주소와 `(0, 0)`으로 반환되는 것을 확인했다. 유효하지 않은 좌표는 셀을 반환하지 않았다. 이 검사는 Windows 앱 통합 검증에 포함됐다. [앱의 표 영역 테스트](../../../apps/editor-native/tests/native_table_flow.rs) · [Windows 검증 기록](nr-07-wrapper-pdf-windows.md)
