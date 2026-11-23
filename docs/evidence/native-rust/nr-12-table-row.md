# NR-12 Windows 표 행 삽입 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

한 쪽에 표시되는 일반 비병합 표에서 지정한 위치에 빈 행을 삽입한다. 표 주소와 기존 셀 내용·서식·치수를 유지한다. 삽입 이후 셀이 한 행씩 이동한다. 순서·스타일·치수는 HWP·HWPX 재열기와 다시 삽입하는 흐름에서 검증했다. 인쇄 본문 영역을 넘어가는 삽입을 강제로 실패시켜 두 파일 형식의 원래 바이트를 확인했다. 래퍼 단위 15개와 통합 2개를 통과했다. [통합 검증](../../../engine/rhwp-wrap/tests/table_rows.rs) · [표 행 계약](../../../engine/rhwp-wrap/.dosa/table_rows.md)

| 로그 | SHA-256 |
| --- | --- |
| `integration.log` | `b06d4d0a05af9c7216cebf3dfa53fd76834ab670568e79b76c670303410bd21d` |
| `unit.log` | `5c6d7d058b25820f8e7675b215303c482600f6bdda23ca135fa37583a29f1a5d` |
| `source-probe.log` | `179ac339eda096ead508e7d20ca2002e47514e48e4a527eb730dd2c9f0c575ae` |

로그 위치는 `build/rhwp-wrap/table-row-qa`다. 열, 삭제, 병합과 여러 쪽에 걸친 표는 후속 범위다.

앱 표 명령에서 오래된 버전·없는 삽입 위치를 구별한다. 기존 2×2 표의 중간에 빈 행을 넣어 기존 셀의 내용과 이동 주소를 확인했다. 한 번 Undo/Redo와 HWP·HWPX 재열기를 포함한 Windows 통합 검사 2개가 통과했다. `build/rhwp-wrap/test-editor-table-row.log` SHA-256은 `ae73439ddc513df2ade8227d4e4ce1c9d0fd9d808e366fa8f7090e1a31b4bf32`다. [앱 표 통합 검사](../../../apps/editor-native/tests/native_table_flow.rs)

실제 편집기 HWND에서 **편집 → 표 위에 행 넣기**와 **표 아래에 행 넣기**를 실행했다. 위에 삽입한 뒤 원래 한글·이모지 셀은 새 주소에서도 활성 상태를 유지했고, 아래에 삽입한 뒤 빈 행과 다른 셀을 확인했다. 구조를 Undo할 때 다시 해석되는 셀 주소의 입력을 막기 위해 본문 위치로 돌아간다. `build/rhwp-wrap/test-editor-table-row-menu-verified.log` SHA-256은 `d720d1237dfa6b103f682b5dbdb71b1f7b65fc171f389d7e1bf26b1ee894f7bb`다.
