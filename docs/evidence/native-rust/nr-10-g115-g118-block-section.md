# NR-10/G115·G118 F3 선택 및 본문 구역 경계

기준 커밋은 `f9f2639d`이다. 레거시 `2a0a60fe`의 `word-boundaries.ts`, `body-navigation.ts`, `word-boundary-patches.mjs`와 브라우저 검사 `verify-basic-word-boundaries.mjs`를 대조했다. F3 첫 입력은 단어, 다음 입력은 최초 위치의 문장 범위를 선택한다. 좌우 화살표 이동은 Shift 없이도 앵커를 유지하며, Esc로 해제한다. 블록 범위가 빈 상태의 삭제는 편집 이력을 만들지 않는다. 일반 텍스트의 기존 선택과 F5 셀 블록은 별도 경로를 사용한다.

Ctrl+Delete는 다음 본문 문단이 있으면 기존 문단 병합을 사용한다. 섹션 끝에서는 양쪽이 단일 단이고 용지 설정이 같으며 기본 바탕쪽 범위에 한해 기존 원자적 `merge_section_boundary`를 호출한다. 엔진이 거절한 객체·필드·독립 머리말·꼬리말 등의 경계는 변경하지 않는다. 일반·중첩 셀은 기존 셀 경로를 따르며 구역 병합으로 넘어가지 않는다.

## 재현

준비 엔진 패치 254개의 SHA-256을 대조했다. Rust 1.93.1 Windows GNU, 비활성 데스크톱과 분리된 임시 프로필에서 아래 필터를 실행한다.

```powershell
& 'build/rhwp-wrap/f3-join/editor.exe' native_f3_and_ctrl_delete_respect_body_section_boundaries native_word_delete_preserves_exact_body_and_cell_boundaries --test-threads=1 --nocapture
```

로그는 `build/rhwp-wrap/f3-join/win32.log`다. 화면 줄 Home/End와 위아래 이동은 이번 F3 경로에 포함되지 않는다. 물리 두벌식과 한컴 한글 직접 비교는 `NOT_RUN`이다.

두 Win32 필터가 각각 HWP·HWPX에서 통과했다. 단일 단 구역은 결합 후 재열기와 한 번의 Undo 후 두 구역 원문을 확인했다. 두 단 구역, 빈 F3 선택 및 중첩 셀 경계에서는 변경을 만들지 않았다. 같은 바이너리의 Unicode 단어 분류·선택 붙여넣기 및 G019 콜백 5건도 통과했다. 추가 로그는 win32-regression.log에 있다.
