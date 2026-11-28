# NR-26 118차 Windows 앱 검수

정규 엔진 259 `41f7050456583572`와 매니페스트 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 동결 소스 `8f54023dafe392dd34a01b74ea4040eb696a5208`, 트리 `45fcc2d88ee324d2c75e70a44a00d3f1a7e628ba`. Windows GNU locked/offline/jobs 1로 다시 링크한 실제 격리 실행이다. 봉인 EXE SHA-256 `9df24d314cf3a51793245f6ad1b0d4f27879e10889a668d6753929ac28c03ff7`. 원시 `build/nr26/preserved-batch118-app`, `results.json` SHA-256 `cf49b59e3de4878088f75dc9d9caa1c53dd192256db22760a033cd9428c56df4`.

## N007 양형식 반복 제목 3행 삭제

`native_openai_n007_delete_third_title_binary`, `native_openai_n007_delete_third_title_xml`은 각각 부모와 격리 자식 1건씩, 모두 종료 0이었다. 5×2 합성 표에서 첫 본문행과 내용 있는 셋째 제목행은 전송 전에 거절됐다. 사용자가 승인을 취소하면 원본 및 Undo 이력을 보존했다. 빈 셋째 제목행은 실제 메뉴에서 승인해 삭제했고 원래 행 높이와 남은 내용·역할, Undo/Redo, 같은 형식 저장 사본과 재열기를 확인했다. 바이너리 사본의 CFB 서명과 양형식 원본 지문도 일치했다. 이번에 [116차 HWPX 시험](nr-12-n007-native-scope.md#116차-hwpx-제목-3행의-마지막-제목행-삭제)을 HWP까지 확장했다. 다쪽과 복합 병합은 N007의 후속 범위다.

## N029 본문과 표 셀의 같은 문구

`window::comparison_test::compare_body_menu_keeps_shared_text_in_the_changed_cell_owner`가 실제 1건을 실행해 종료 0이었다. HWP·HWPX 각각 본문과 표 2행 1열에 같은 문구를 배치하고 셀만 바꿨다. 비교 창은 해당 셀의 한 변경만 표시했고 이전과 이후 텍스트 및 정확한 셀 이동을 확인했다. 취소와 탭 전환에서는 현재 위치가 보호됐고, 조회는 Undo 이력을 만들지 않았다. 두 파일의 바이트는 유지됐다. 이번 대조는 구조를 구분하는 비교 창과 위치 이동 범위다.

## N014 그룹 글상자 보기 거절

`window::window_tabs_test::window_table_caption_test::native_selected_textbox_modal_recovers_both_formats`는 부모와 격리 자식 각 1건, 종료 0이었다. HWP와 HWPX에서 기존 직속 글상자 시험을 통과했고, 그룹 자식 위에서는 기존 문단 편집과 보기 저장 메뉴를 모두 거절했다. 잘못된 소유, TSF, 취소와 적용, 재열기와 Undo를 함께 확인했다. 그룹 자식의 실제 렌더 경로를 독립 검증해 저장하는 단계가 남아 있다.
