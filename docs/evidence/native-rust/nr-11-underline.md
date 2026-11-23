# NR-11 본문 단일 밑줄 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

래퍼는 일반 본문의 검정 단일 밑줄을 설정·해제하고 현재 상태를 조회한다. 윗줄, 점선 및 색 있는 기존 밑줄은 별도 상태로 반환하고 해당 범위의 변경을 거절한다. 한글·이모지와 기존 굵기·기울임, 세 가지 고급 밑줄 특성, HWP·HWPX 재열기 및 무변경 바이트를 검증했다. 래퍼 단위 9개, 밑줄 통합 2개, 기존 서식 회귀 4개가 통과했다. 응용 창 표시·입력은 후속 범위다. [밑줄 통합 검사](../../../engine/rhwp-wrap/tests/underline.rs)

| 로그 | SHA-256 |
| --- | --- |
| `unit.log` | `1d8c6f5438ece0385afb39a57c689f6f9b3a9bc28e99fde6efbd87ea5c8e7e0a` |
| `integration.log` | `16701cea6953b21ecfc1789d3c120e4154f8f3af2df1a63518a019465dfa4e7e` |
| `character-format-regression.log` | `586caaa2fa3c1e6ee5003feffda7c807d24d0ec06ca37e322f3b19b5ad13b0c0` |

로그 위치는 `build/rhwp-wrap/underline-qa`다.

앱 현재 버전에서 이모지의 정확한 바이트 범위에만 단일 밑줄을 적용했다. HWP·HWPX 재열기, 스타일 조회, 해제·Undo, 같은 요청과 이전 버전 처리를 포함한 통합 검사 2개가 통과했다. Windows DirectWrite 검사 3개에서는 단일 밑줄 플래그를 실제 TextLayout이 사용하는 것을 확인했다. `test-editor-underline-app.log` SHA-256은 `bfe212f58b1e5c61d48119326185f9ebcdf7b297ec478b6578e1a8d004506e45`이고 `test-editor-underline-render.log` SHA-256은 `b17e6d28143818d60583a15d834353fc5b37e7bbda34fb8fa97a094658a7f066`다. [앱 글자 서식 검증](../../../apps/editor-native/tests/native_character_format.rs)

Windows 실제 편집기 창에서 한글을 역방향으로 선택한 뒤 `Ctrl+B`, `Ctrl+I`와 메뉴의 밑줄을 적용했다. 키를 누른 채 발생하는 반복 입력이 굵기를 두 번 토글하지 않고, 선택한 두 글자의 세 서식이 실제 쪽 배치에 반영됐다. 창 바이너리 검사 76개가 통과했다. `test-editor-character-shortcuts.log` SHA-256은 `d0a5d7ddff10b6706c97705578edc4ea76b8076df5e3ead849ca705c7cb47956`다. [편집기 메뉴](../../../apps/editor-native/.dosa/document_menu.md)
