# 연결 폴더 검증

## 자기 계약과 사용 계약

임시 저장소와 Windows 원본 폴더 두 개를 사용한다. 업무별 연결, 중첩 항목, 이전 스키마 복원, 연결 중복, 이동한 뒤 해제, 원본 바이트 보존을 확인한다. 디렉터리 재분석 지점을 만드는 검사는 해당 권한이 있는 Windows에서 앱 Cargo 테스트의 `--features workspace-reparse-tests`와 `--include-ignored`로 별도 실행한다. [검증 코드](../../src/workspaces/linked_folder_tests.rs)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 루트 연결과 해제가 원본을 유지한다 | 업무마다 폴더를 연결해 다시 연다. 루트를 이동한 뒤 연결을 해제하고 같은 원본 바이트를 확인한다. | `roots_reopen_per_workspace_and_detaching_a_missing_root_leaves_files_intact` |
| 비정상 경로와 Windows 연결 지점을 차단한다 | 상위 이동과 특수 경로를 파서에 넘긴다. 연결점이 목록에서 빠지고 직접 경로로도 열리지 않는지 검사한다. | `rejects_relative_escape_root_prefixes_streams_and_devices`, `junctions_and_symlinks_cannot_redirect_a_folder_listing` |
| 확인한 경로를 여는 동안 이름 변경을 막는다 | 중첩 경로의 핸들을 유지할 때 상위 디렉터리의 이름 변경이 실패하고, 핸들을 닫으면 성공하는지 확인한다. | `checked_path_pins_ancestors_against_rename_during_listing` |
| 보유한 문서의 폴더에 다른 파일을 교체 저장할 수 있다 | 업무 저장소 폴더 자체를 연결하고 그 안의 문서를 보유한 채 업무 이름을 바꿔 스냅숏을 교체하고, 이웃 파일을 임시 파일 교체로 저장한다. 보유한 문서의 쓰기·이름 변경과 폴더 이름 변경은 계속 실패한다. | `a_held_linked_document_lets_the_store_in_its_folder_replace_its_snapshot` |
