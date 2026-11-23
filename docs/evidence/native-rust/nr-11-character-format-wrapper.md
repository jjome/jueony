# NR-11 본문 굵게·기울임 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

래퍼 단위 검사 5개와 통합 검사 3개가 통과했다. 한글·이모지 범위에서 굵게와 기울임을 설정하거나 해제하고, 겹치는 범위에 한 속성만 바꿀 때 나머지 속성이 유지됨을 확인했다. HWP·HWPX로 다시 연 뒤 같은 범위를 재편집했다. 이미 같은 서식, 잘못된 범위와 표 앵커가 있는 문단에서 두 형식의 바이트가 유지됐다. 표시용 글자 런에도 굵기와 기울임을 반환한다.

`build/rhwp-wrap/character-format-qa`의 `unit.log` SHA-256은 `4e63c5ba141f1d30aa2e08beeb10f0fcbbf90933d3be97723beee1b3ed28c833`이고 `integration.log`의 SHA-256은 `4bfd083fd39b34358c8ff4893a09bb5d27bfa12333c4ecc24886f633fc088cbe`다. 밑줄, 글꼴, 특수 영역과 앱 버튼은 후속 범위다. [래퍼 서식 검증](../../../engine/rhwp-wrap/tests/character_format.rs)
