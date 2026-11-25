# NR-24 작성 트리의 파일 및 하위 폴더 수정 금지

기준 38e29cd18463488cf463bcd682ee602237bcfb29. 작성 트리에서만 현재 업무의 WorkspaceMutations와 선택한 FolderRelativePath를 넘긴다. 연결 자료, 선택 없음, 루트 행은 이 메뉴의 대상에서 제외한다. HWP/HWPX 행은 Document, 실제 폴더 행은 Folder로 전달한다. select_protection_item이 만든 토큰은 메뉴나 대화 상자를 열었던 행의 업무 루트, 정책 경로, 파일과 조상 ID에 묶인다. 적용 시 패널도 동일 선택인지 확인하고 토큰을 set_item_protection에 넘긴다. 교체된 객체나 루트는 거절된다.

item_protection 및 set_item_protection 결과의 directly_locked로 설정/해제 메뉴를 결정한다. protected_ancestor는 가장 가까운 보호 조상의 실제 경로다. 해당 경로는 읽기 전용 상태와 함께 표시한다. 자체 잠금을 해제해도 상위 폴더 보호가 남을 수 있다. 오류는 상태 미확인으로 표시한다. 적용 뒤 결과로 선택 행을 다시 그린다.

기존 Windows 캐시의 독립 하니스에서 test.exe mutation --nocapture --test-threads=1 실행 결과 10건 통과. HWP/HWPX 시험 자료의 폐기 사본에서 직접 설정과 해제, 조상 보호 유지와 경로, 편집 준비 거절, 동일 바이트 교체 뒤 오래된 선택 거절을 확인했다. 엔진 문서 열기와 실제 트리 메뉴 클릭은 이 하니스에 포함하지 않았다. 로그는 build/nr24-item-protection/tests.log다.

새 호출은 트리 메뉴가 상태를 조회하거나 변경할 때만 사용한다. 일반 편집 트랜잭션의 I/O 경로에는 호출이 추가되지 않았다. UI 통합 뒤 기존 및 새 경로의 프로필·정책 파일 열기와 입력 지연을 동일 합성 문서에서 ETW 파일 I/O 또는 호출 계측으로 비교할 수 있다. 이번 실행에서는 지연이나 I/O 횟수를 계측하지 않았다.
