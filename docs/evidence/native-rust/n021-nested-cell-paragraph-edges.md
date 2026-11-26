# NR-16 N021 한 단계 중첩 셀 문단 선택

기준 9a43f6d253f793d3204b8a73559244b86a5459cf. 직접 셀의 Ctrl+Shift+Home/End와 같은 기존 Win32 dispatch를 사용한다. 현재 리비전과 쪽의 한 단계 중첩 셀 캐럿에서 입력 필드·블록 선택을 제외하고 정확한 잎 문단의 UTF-8 양끝으로만 확장한다. 기존 앵커와 셀 경로를 넘기고 조판·텍스트 검사를 통과해야 선택을 게시한다. 더 깊은 중첩, 복합 선택, 다른 문단과 셀은 범위 밖이다. 기존 TSF 조합 및 렌더 가드는 변경하지 않았다.

window::word_delete_test::native_nested_cut_confirms_exact_leaf_and_preserves_sources_in_both_formats에 실제 HWND 합성 조합키, 지정 잎의 캐럿 좌표, 선택 표시, 본문 범위 부재, HWP/HWPX 원본 보존 단언을 추가했다. 이 표적은 이어서 기존 이웃 문단과 Undo를 검사한다. git diff --check 통과. #17 검증 중 타입 검사·링크·GUI 실행은 보류했다. 실제 IME, 사용자 입력, 외부 클립보드 미사용.
