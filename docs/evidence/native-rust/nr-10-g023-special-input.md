# NR-10/G023 특수 공백과 하이픈 입력

`ec676e5e` 기준으로 레거시 `2a0a60fe`의 `apps/editor/src/shortcuts/keymap.ts`와 `apps/editor/src/adapters/rhwp/basic-text-commands.ts`를 대조했다.

| Windows 키 | 문자 |
| --- | --- |
| Alt+Space | U+2007 FIGURE SPACE, 고정폭 빈 칸 |
| Ctrl+Alt+Space | U+00A0 NO-BREAK SPACE, 묶음 빈 칸 |
| Ctrl+Shift+- | U+00AD SOFT HYPHEN, 무른 하이픈 |

편집 창은 위 키 메시지만 먼저 처리해 일반 문자 메시지가 중복 생성되지 않게 한다. 문자 하나를 기존 UTF-8 범위의 삽입·선택 교체로 기록한다. 여러 문단 본문 선택은 기존 원자적 본문 붙여넣기 경로의 보호 조건을 사용한다. 직접 편집 가능한 셀 한 문단도 기존 편집 경로를 사용한다. 합성 TSF 조합 중 단축키는 문서를 변경하지 않으며 조합의 취소 동작은 TSF에 남는다.

## Windows 재현

Windows GNU Rust 1.93.1, 준비 엔진, 비활성 데스크톱과 별도의 임시 프로필을 사용한다.

```powershell
& 'build/rhwp-wrap/special-input/editor.exe' native_special_spaces_and_hyphen_roundtrip_body_and_cell g019_ native_f3_and_ctrl_delete_respect_body_section_boundaries native_body_format_copy_reviews_and_applies_as_one_edit_in_both_formats --test-threads=1 --nocapture
```

물리 한국어 IME, 한컴 한글 직접 비교, 실제 줄바꿈·조판, AltGr 레이아웃 및 중첩 셀·복합 개체의 입력은 이번 검증 범위 밖이다.

최종 테스트 6건이 통과했다. 세 키의 HWP·HWPX 본문 및 직접 셀 입력, 이모지의 역방향 선택 대체, 반복 메시지 차단, 합성 조합 중 문서·선택 보존, 한 차례 Undo와 재열기를 확인했다. Ctrl+Delete, F3, 모양 복사 및 기존 G019 콜백 검사도 통과했다. 여러 문단 특수 문자 교체는 기존 붙여넣기 경계를 재사용하며 G023의 표적 확인은 한 문단에서 실행했다. `build/rhwp-wrap/special-input/win32.log`와 `prepared.log`를 로컬에 보존했다.
