# NR-11 본문 굵게·기울임 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

래퍼 단위 검사 5개와 통합 검사 3개가 통과했다. 한글·이모지 범위에서 굵게와 기울임을 설정하거나 해제하고, 겹치는 범위에 한 속성만 바꿀 때 나머지 속성이 유지됨을 확인했다. HWP·HWPX로 다시 연 뒤 같은 범위를 재편집했다. 이미 같은 서식, 잘못된 범위와 표 앵커가 있는 문단에서 두 형식의 바이트가 유지됐다. 표시용 글자 런에도 굵기와 기울임을 반환한다.

`build/rhwp-wrap/character-format-qa`의 `unit.log` SHA-256은 `4e63c5ba141f1d30aa2e08beeb10f0fcbbf90933d3be97723beee1b3ed28c833`이고 `integration.log`의 SHA-256은 `4bfd083fd39b34358c8ff4893a09bb5d27bfa12333c4ecc24886f633fc088cbe`다. 밑줄, 글꼴, 특수 영역과 앱 버튼은 후속 범위다. [래퍼 서식 검증](../../../engine/rhwp-wrap/tests/character_format.rs)

서식 조회는 본문 내부 위치, 문단 끝의 마지막 글자, 빈 문단의 상속 서식을 구별한다. 한글·이모지 위치와 두 형식 재열기를 포함한 단위 검사 6개와 통합 검사 4개가 통과했다. `build/rhwp-wrap/character-query-qa`의 `unit.log` SHA-256은 `5bf63e4dbc614dbe5f16bdf86046cb3648f0650ae3cf29cc22db3a9076c467ca`이고 `integration.log` SHA-256은 `7879e346c9dfd54cda485725359f3eab6d00f11abbaf2af2bab3ba981821738d`다.

앱의 버전형 본문 서식 명령에서 오래된 문서 버전과 이미 적용된 요청을 구별하고, Undo 및 HWP·HWPX 재열기 후 실제 스타일을 검증했다. Windows 앱 라이브러리 통합 검사 1개가 통과했다. `build/native-main-migration/undo-probe/app-format-test.log`의 SHA-256은 `280a94badd21d868f1478a85e1c6464f07ef8539293c8c1d489edbc017510d7a`다. [앱 서식 통합 검사](../../../apps/editor-native/tests/native_character_format.rs)

Windows DirectWrite 통합 검사 3개가 통과했다. 실제 레이아웃이 본문의 굵기·기울임 네 가지 조합을 모두 사용하고 확대 후 기준선이 엔진 좌표와 일치함을 확인했다. `build/rhwp-wrap/test-editor-render-style.log` SHA-256은 `be3a917adac3a45aeb81af90c8d14d13c1ac28ddda5b1cb5296590b10fec0269c`다. [DirectWrite 표시](../../../apps/editor-native/.dosa/render.md)

앱에서 현재 버전의 문단 끝 서식을 조회한다. 이전 버전 및 UTF-8 중간 위치 거절, Undo·Redo로 복원한 서식과 HWP·HWPX 재열기 결과를 Windows 통합 검사 1개에서 확인했다. `build/native-main-migration/undo-probe/app-format-query-test.log`의 SHA-256은 `3c68efd854d4f035b55ce3386029603e5999a2485b1a59414afd6fd563360f90`다.
