# 58차 단계2 정적 준비

1d5d19f90412bf19b716a3ae1c80de1c607375cd를 보존했다. N022 abd0325b → 8b2f86527, G091 TSF 문서 ab4df80a → 44db3940b 순으로 충돌 없이 적용했다. stable patch ID는 각각 0d165fa9432086dc3f0ba0879564875fa9b6b3ec과 081120cfe6d41eff379f245df90b2a719fbe2f61로 원본과 일치한다.

앱 bin jueony-editor-native에서 각각 --exact --test-threads=1 --nocapture로 실행한다.

- native-isolated-desktop-tests의 window::window_paragraph_measure::tests::n022_pdf_shortcut_keeps_priority_over_left_margin_alias. 양형식에서 Ctrl+Shift+E PDF 취소와 모달 중 편집 금지, Ctrl+Alt+F5 왼쪽 1pt, 재열기 및 Undo를 확인한다.
- 같은 격리 구성의 window::window_paragraph_measure::tests::n022_margin_chords_preserve_table_cell_and_body. 기존 Ctrl+F7/F8와 오른쪽·왼쪽 여백 대조를 유지한다.
- 기존 PDF 키 조합 단위 대조 window::tests::pdf_export_requires_both_shortcut_modifiers.

G091은 문서만 포함한다. Rectangle 소유의 TSF 텍스트 스토어, 조합·확정 및 캐럿 기하 결속과 단회 적용이 선행 조건이다. 실제 한글 IME의 키 소비·후보 창·확정 순서는 검증하지 않았다. 기존 합성 WM_CHAR 대조를 유지한다.

임시 기준 8ffb019a2에서 57차 44abbbb47과 변경 파일 교집합은 없다. 57차 승인 후 window.rs의 기존 PDF/N022 키 라우팅·모달 경계, N020/N019 등록과 G091 합성 HWND 등록을 다시 대조한다. 향후 TSF 제품 후보가 들어올 때는 window.rs·preview.rs 공유 범위를 별도로 비교한다. git diff --check 및 등록을 정적으로 확인했다. Cargo·링크·실행은 하지 않았다.
