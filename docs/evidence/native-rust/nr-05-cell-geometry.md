# NR-05 Windows 표 셀 캐럿·클릭 좌표 검증

2026-11-24 · Windows x64 GNU · 고정 rhwp 엔진

직속 비병합 표의 일반 한 문단 셀에서 논리적 UTF-8 위치에 해당하는 캐럿을 쪽 기준 DIP로 조회한다. 쪽의 좌표를 전달하면 같은 셀에서 가장 가까운 유효 위치로 해석한다. 래퍼 단위 23개와 통합 1개에서 한글과 이모지, 빈 셀, 본문과 구분, 잘못된 쪽·바이트·좌표·주소, 병합·보호·다문단 셀의 거절, 조회 전후 두 형식의 직렬화 바이트를 확인했다. [표 셀 좌표](../../../engine/rhwp-wrap/.dosa/cell_geometry.md) · [통합 검증](../../../engine/rhwp-wrap/tests/cell_geometry.rs)

`build/rhwp-wrap/cell-geometry-qa`의 `unit.log` SHA-256은 `34a092b55c4f2d064e731c6e395263df6a7b7d76ab09f8f11f38a8e4df08ceea`이고 `integration.log` SHA-256은 `2bf6fc5b702eecf7d5f2b40aedaaf00557621ffc1a8a7f2a1107f907e587f332`다. 창에서의 셀 편집과 입력 반응 시간 실측은 후속 범위다.

앱의 현재 문서 버전에 셀 주소와 좌표를 연결했다. Windows 통합 검사 1개에서 두 형식으로 재열기 뒤 이모지 뒤 캐럿으로 되돌아오는 적중, 오래된 버전, 다른 쪽과 잘못된 바이트를 확인했다. `test-editor-cell-geometry-app.log` SHA-256은 `593578b028cdb410577318283aa0407d1a8ef7416df9ea672e59e971e5fda253`다. [앱 셀 좌표 검증](../../../apps/editor-native/tests/native_cell_geometry.rs)

표 바깥을 클릭하면 화면에 이미 표시된 셀 영역을 이용해 엔진의 셀 검사를 건너뛴다. 셀 캐럿·적중을 검사할 때는 글줄과 그림 바이트를 별도로 복제하지 않고 셀 영역만 투영한다. 같은 쪽의 PNG가 전체 미리보기에 그대로 표시되며 표 캐럿과 적중 결과도 동일함을 확인했다. Windows 최적화 셀/그림 통합 테스트 3개가 통과했다. `build/rhwp-wrap/test-editor-geometry-projection.log` SHA-256은 `77f2ad6f02d8f7db99480610a478c305fb312dfd35f4ced6f58c7ba60fb77b7c`다.

셀 투영 변경 뒤 래퍼 단위 테스트에서 사용하는 `PageRange`를 테스트 범위에서 가져오도록 수정했다. 이후 Windows 최적화 래퍼 단위 26개가 통과했다. [래퍼 검증 로그와 범위](../../../engine/rhwp-wrap/.dosa/paragraph_alignment.md)
