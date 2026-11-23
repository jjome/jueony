# NR-05 Windows 표 셀 캐럿·클릭 좌표 검증

2026-11-24 · Windows x64 GNU · 고정 rhwp 엔진

직속 비병합 표의 일반 한 문단 셀에서 논리적 UTF-8 위치에 해당하는 캐럿을 쪽 기준 DIP로 조회한다. 쪽의 좌표를 전달하면 같은 셀에서 가장 가까운 유효 위치로 해석한다. 래퍼 단위 23개와 통합 1개에서 한글과 이모지, 빈 셀, 본문과 구분, 잘못된 쪽·바이트·좌표·주소, 병합·보호·다문단 셀의 거절, 조회 전후 두 형식의 직렬화 바이트를 확인했다. [표 셀 좌표](../../../engine/rhwp-wrap/.dosa/cell_geometry.md) · [통합 검증](../../../engine/rhwp-wrap/tests/cell_geometry.rs)

`build/rhwp-wrap/cell-geometry-qa`의 `unit.log` SHA-256은 `34a092b55c4f2d064e731c6e395263df6a7b7d76ab09f8f11f38a8e4df08ceea`이고 `integration.log` SHA-256은 `2bf6fc5b702eecf7d5f2b40aedaaf00557621ffc1a8a7f2a1107f907e587f332`다. 창에서의 셀 편집과 입력 반응 시간 실측은 후속 범위다.

앱의 현재 문서 버전에 셀 주소와 좌표를 연결했다. Windows 통합 검사 1개에서 두 형식으로 재열기 뒤 이모지 뒤 캐럿으로 되돌아오는 적중, 오래된 버전, 다른 쪽과 잘못된 바이트를 확인했다. `test-editor-cell-geometry-app.log` SHA-256은 `593578b028cdb410577318283aa0407d1a8ef7416df9ea672e59e971e5fda253`다. [앱 셀 좌표 검증](../../../apps/editor-native/tests/native_cell_geometry.rs)
