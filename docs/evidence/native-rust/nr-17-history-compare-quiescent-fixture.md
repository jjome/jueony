
# NR-17 · 이력 비교의 정지 저장소 fixture

21차 비GUI 원시 로그는 history_version_compare_tests.rs:31의 전체 파일 읽기에서 OS 33을 기록했다. 21차 캐시를 읽기 전용으로 사용한 외부 모듈 하니스에서 기존 fixture의 실패 메시지에 저장소 상대 경로만 추가해 재현했다. 첫 실행에서 workspace-3.git/jueony-pack.lock을 읽다가 OS 33, 종료 101. WorkspaceHistory::record_edit가 예약한 백그라운드 pack의 pack_matching이 해당 파일에 배타적 파일 잠금을 건다.

fixture만 기존에 초기화한 폐기 저장소를 History::open으로 열고 동기식 History::record_edit를 호출한다. 실제 비교 경로 및 전체 파일 바이트, 잘못된 업무·문서·형식·버전과 변조 ref 오류 단언은 유지한다. R01 이전 변경과 별도 커밋이다.

21차 읽기 전용 rlib에 같은 모듈을 연결한 Windows GNU 소형 외부 하니스에서 수정 후 3회 연속 통과했다. 각 1건이 HWP·HWPX를 수행했다. 원래 정확 필터는 document_history::version_compare::tests::compares_two_git_versions_in_both_formats_without_editing_live_documents_or_history, 외부 별칭은 comparison::compares_two_git_versions_in_both_formats_without_editing_live_documents_or_history다. 새 GUI 및 전체 라이브러리 링크는 하지 않았다.

재현 build/history-compare-fixture/run.ps1 및 -Fixed. 원시 로그 SHA-256 before.log 5c7f664011850ab0aecc30010e19cd8cfc96db4831aa189c50ed8e7b79db1526, fixed.log c6e17da6791d409cf376f34a26014f40d1a4b2bba99629e2f906adfa4288fdd1.
