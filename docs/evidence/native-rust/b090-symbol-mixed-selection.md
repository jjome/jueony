# B090 문자표의 혼합 Unicode 역선택 적용

기준 d436c6ad571d77c339f51ce514f4b943c115e34b. 사용자 진입점은 WindowState::insert_symbol → choose_symbol → 현재 Preview::insert_character다. 기존 문자표 테스트는 빈 선택 취소와 한글·보조 평면 문자 반환을 확인하고, 기존 Preview 표적은 한 이모지 역선택을 대체한다.

새 표적 symbol_dialog::tests::b090_symbol_replaces_mixed_reverse_selection_and_undoes_once는 그 삽입 경로를 직접 호출한다. HWP/HWPX 한 문단의 한글·독립 이모지·ASCII 역선택에서 유효한 UTF-8 바이트 경계, 선택 범위만 대체, 캐럿과 단일 리비전, 같은 형식 사본 재열기, 한 번 Undo/Redo 및 원본 보존을 단언한다. 복합 grapheme 분절, 모달 중 탭 변경, 다른 셀 및 표 셀 삽입은 이번 시험 범위 밖이다.

7641811bb 독립 소스 사본에서 후보 symbol_dialog.rs만 얹고 읽기 전용 캐시의 격리 앱 및 의존 메타데이터를 사용했다. Windows GNU rustc --test --emit=metadata 종료 0, git diff --check 통과. 로그는 build/b090/check.log다. 새 링크·실행은 하지 않았다. 제품 로직은 변경하지 않았다.
