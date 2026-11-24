# NR-22 N034 · Win32 인용 원본 열기 경계 확인

기준은 7e4d7172b84880241aa77e557a9b15931da4fb21이다. [검색 대화상자](../../../apps/editor-native/src/reference_selection_dialog.rs)는 발췌 미리보기와 인용 선택을 제공한다. [승인 대화상자](../../../apps/editor-native/src/reference_review_dialog.rs)는 발췌와 좌표를 표시하고 전송 승인 또는 취소를 반환한다. Window의 SelectedReference 처리는 승인 연동에 사용된다. Win32에서 인용을 원본 탭과 위치로 여는 명령을 찾지 못했다. load_citation 및 load_mixed_source의 앱 소스 호출은 자료 모듈 내부 전달과 시험에 한정된다.

    git grep -n -E 'load_citation\(|load_mixed_source\(|원본 열기' 7e4d7172 -- apps/editor-native

원본 활성화 경로를 추가하지 않았다. 동일한 검색·승인 모듈로 만든 기존 오프라인 Windows 하니스에서 보조 회귀 8건을 다시 실행했다. 합성 HWP/HWPX 본문·셀의 정확한 미리보기, 두 업무의 동명 파일 격리, 교체·공유 잠금·삭제 후 미리보기 거절, 승인 시 원본 변경 검사가 통과했다. 이는 미리보기와 승인 모듈의 증거이며 원본 탭이나 캐럿이 실제로 이동하는 증거는 없다.

    build/nr22-n035-refresh-button/n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

로그 build/nr22-n034-open-audit/protection.log · SHA-256 4AA85ACCAC1BCBF943CFF9BA304170D0FB6282E6227A88253920C04BC9F822CC. 실제 대화상자 입력과 원본 열기 통합 검사는 미실행이다. 후속 조건은 Win32에 선택 인용의 원본 활성화 진입이 연결되는 것이다.
