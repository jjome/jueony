# NR-26 117차 Windows 재시작과 파일 재열기

정규 엔진 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 시험 소스 동결 `2fff0535800478d1f188fccd9bb2aa655f9c55c7`, 트리 `4a32a6e1df8aadf8c886b5f07ab5edd1e10ac4ae`. Windows GNU locked/offline jobs 1의 새 격리 시험을 실행했다. 봉인 EXE SHA-256 `6448df43323715f12dff70f11e31b0fa174c26809eff2d461d747a7102bbf4f4`. 원시 `build/nr26/preserved-batch117-app`, `results.json` SHA-256 `1c650183e61d5fe962f6468278557fb053900d437daaa57c113a3c2ad8ae854d`.

## G099 상속 머리말의 저장된 쪽 복원

`window::window_footnote_test::g099_inherited_header_restores_only_on_saved_page_in_both_formats`는 부모·격리 자식 각 1건과 종료 0을 기록했다. 실행 중 새 프로세스의 `g099_inherited_header_restart_probe`도 성공했고 부모는 해당 자식의 실제 1건 결과와 HWP·HWPX 각각의 거절·복원 표식을 확인했다.

합성 두 구역 문서의 첫 쪽에서 직속 머리말이 타이핑용 본문 캐럿 기하 범위 밖임을 확인했다. 표시 쪽의 머리말 텍스트와 편집 메뉴의 소유자는 두 쪽에서 같았다. 두 번째 쪽의 본문 위치를 Win32로 클릭한 뒤 상속 머리말에서 이모지를 포함한 역방향 선택을 저장했다. 새 프로세스는 같은 소유자의 첫 쪽에서 이전 선택을 적용하지 않았고, 두 번째 쪽에서는 앵커·포커스와 본문 복귀 위치를 복원했다. 원본 바이트, 리비전과 저장 필요 여부를 두 형식에서 확인했다. 제품 범위 변경 없이 [116차 시험의 초기 기하 조건](nr-26-batch116-independent.md#정규-앱)을 교정한 결과다.

## N031 같은 파일을 다시 연 뒤의 완료 재전달

`n031_verified_completion_does_not_follow_reopened_document`와 기존 탭 전환 대조 `n031_verified_completion_does_not_follow_switched_tab`는 각각 실제 격리 시험 1건과 종료 0을 기록했다. 두 시험의 stderr에서 HWP·HWPX 각각의 읽기 증명과 별도 편집 승인 표식을 확인했다.

저장하지 않고 닫았다가 같은 파일을 열면 새 `DocumentId`가 부여된다. 그 문서의 초기 첫 문단에서 이전 타이머와 승인을 다시 전달한 뒤, 실제 찾기 메뉴로 둘째 구역까지 이동해 한 번 더 전달했다. 두 위치에서 새 문서의 리비전·본문·선택·통지와 업무 상태, 원본 바이트가 보존됐다. 닫기 취소, 저장하지 않고 닫기, 새 문서의 Undo 이력 부재를 함께 확인했다. [115차](nr-26-batch115-independent.md#n031-동일-파일-재열기)의 재전달 전 실패를 교정했고, 모델 통신은 합성 루프백에서 실행했다.
