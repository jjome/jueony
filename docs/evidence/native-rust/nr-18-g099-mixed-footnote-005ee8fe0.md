# NR-18 G099 혼합 직접 서식 각주의 동명 문서 교체

기준 005ee8fe0. 기존 G099에는 같은 경로의 머리말 굵기 변경과 각주 복원 차단이 있다. 이번 독립 후보는 동일 본문과 동일 각주 문구를 가진 별도 합성 문서 두 개를 만든다. 두 시료는 각주 직접 문자 모양 0/1을 섞고, 원본과 교체본의 각주 표지는 각각 “가😀” 및 “가😀나” 다음에 둔다. 기존 N016 표적·제품 코드는 수정하지 않았다.

처음 실행에서는 실제 각주 메뉴에서 보조 평면 문자 전체를 UTF-16 역방향으로 선택해 보기 상태를 저장한다. 새 프로세스는 HWP와 HWPX 각각에서 정확한 원본 각주·본문 위치, 역선택, 리비전 및 원본 바이트를 확인한다. 탭을 닫고 다른 위치의 각주를 가진 별도 시료를 같은 파일명으로 씌우면 동일 텍스트에서도 이전 선택 대신 기본 위치가 나타나야 한다. 두 번 모두 선택 보기만 사용하며 저장 원본 바이트는 그대로다.

Windows GNU Rust 1.93.1의 --test -Zparse-crate-root-only=yes와 git diff --check 종료 0. 기존 합성 시료 XML에서 root 각주 컨트롤 2개와 서로 다른 문자 모양 정의 0/1을 확인했다. 원시 로그 build/g099-mixed-footnote/{parse,seed}.log. 대형 Cargo·타입 검사·링크 및 실제 양형식 재시작은 실행하지 않았다.

정확한 HWND 표적 window::window_footnote_test::g099_mixed_footnote_reverse_selection_rejects_same_name_replacement. 자식 필터 window::window_footnote_test::g099_mixed_footnote_replacement_probe는 부모가 임시 루트와 함께 실행한다.


## 52차 실패의 독립 EDIT 진단

e1ca498cff3b45d60174b1284f284ed38f0751ad의 52차는 처음 선택을 만들 때 예상 (6,4), 실제 (6,3)으로 종료 101이었다. 독립 Windows 데스크톱의 표준 EDIT에 동일 ACP 위치로 surrogate 쌍을 넣고 6에서 Shift+Left를 보냈다. 첫 키의 EM_GETSEL은 [4,6], 둘째는 [3,6]이었다. 왼쪽 끝만 이동했으며 독립 비활성 데스크톱의 GetCaretPos X는 -20000이어서 좌표 판정에는 사용하지 않았다. 원시 build/g099-edit-boundary/edit.log와 EditProbe.cs를 보관했다.

기존 시험 드라이버는 역선택마다 무조건 Shift+Left를 두 번 보냈다. 혼합 각주 표적의 초기 선택만 목표 ACP에서 멈추는 기존 제품 헬퍼에 연결했다. 기대값과 제품 복원분기, 변경 문서 거절, 양형식 원본 보존 단언은 유지했다. e1ca498c의 비캡처 워커 경로도 이 파일에 반영했다. Rust 구문 및 diff 검사 종료 0. 수정 후 실제 앱 양형식 및 재시작 시험은 새 링크 없이 미실행이다.
