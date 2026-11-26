# NR-16 N021 직접 셀의 Ctrl+Shift+Home/End

기준 6c5bb4cde. 기존 Win32 키 라우팅의 TSF 조합·렌더·모달 가드를 유지한다. 일반 직접 셀의 텍스트 포커스는 종전에는 본문에 진입하지 않았으나 이 두 키가 모두 무동작이었다. 이제 현재 셀 문단의 첫/끝 UTF-8 경계까지만 확장하고 기존 앵커를 유지한다. 다른 문단·셀, 중첩 셀, 병합 영역과 본문 교차 선택은 열지 않는다.

기존 메모리 표적 preview::tests::table_cell_selection_edits_only_its_scoped_unicode_paragraph에 한글·보조 평면 이모지 혼합 선택의 역방향 Home과 정방향 End, 동일 소유자와 리비전, 본문 선택 부재를 추가했다. 기존 다른 셀 TSF 쓰기 거절과 정상 Undo/Redo 검사는 이어서 유지한다. 제품 Window 파일은 수정하지 않았다. git diff --check 통과; #17 링크 중 새 Rust 빌드와 Win32 실행은 하지 않았다. 외부 두벌식과 탭 전환 종단은 미검증이다.
