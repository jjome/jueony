# NR-23 N038 평면 표 셀 치환의 마스킹 승인

기준 733cc726d. 기존 저장 셀 한 문단 레시피를 업무 기록 AI 요청과 별도 기록 저장에서 실행할 수 있다. 모델에는 replace_cell과 슬롯 1만 보낸다. 기존 스키마, 양식, 행·열 명령을 유지한다. 로컬 승인에는 실제 셀 주소와 전후 값이 보인다.

지원 범위는 문서의 유일한 직접 본문 평면 표, 최대 256셀, 각 셀 1×1과 한 문단, 값이 있는 목표 셀의 단일 일반 텍스트 치환이다. 레거시 레시피의 정확한 원문 및 표 기하 검증을 먼저 수행한다. 요청 준비 때 전체 문서의 같은 형식 정규화 바이트를 로컬에 묶고, 승인 단계마다 다시 비교한다. 사전 편집 후 같은 형식으로 저장하고 다시 열어 표 주소·격자·다른 셀 문구와 대상 정렬·굵기·크기·색 및 표 기하가 그대로인지 확인한다. 최종 적용은 기존 파일 바인딩, TSF, 리비전 및 업무 편집 잠금을 사용한다. 별도 저장을 택하면 기존 G088 기록 게시 트랜잭션으로 셀 편집과 게시를 묶는다.

오프라인 Windows GNU의 build/rhwp-wrap/nr23-n038-cell-ai에서 wrapper.ps1, lib.ps1, bin.ps1을 실행했다. editor-tests.exe에 --include-ignored --test-threads=1 --nocapture와 아래 표적을 전달했다.

- n038_model_cell_save_preserves_flat_table_and_approval_boundaries 통과. HWP/HWPX actual HWND·WinHTTP localhost, 전송 취소 시 무접속, 편집 취소, 승인 중 원본 파일 ID 교체 및 상위 보호·TSF 조합 거절, 게시 게이트 공유 위반 원복, 정상 저장, 이웃 셀·원본 보존·같은 형식 재열기와 단일 Undo.
- n038_model_table_save_ui_publishes_edit_and_recording_together 및 n038_table_delete_model_replays_only_the_approved_slot 통과. 기존 삽입 별도 저장, 기존 삭제의 실제 AI 승인 재생을 확인했다.
- delete-save.ps1 뒤 delete-save.exe --test-threads=1 --nocapture 통과. HWP/HWPX 기존 빈 행·열 삭제와 별도 저장 조합을 제품 서비스의 합성 응답으로 추가 검증했다. 별도 저장 버튼의 삭제 조합은 실제 HWND로 다시 실행하지 않았다.

실행 근거는 같은 폴더의 표적명.log와 delete-save.log다. 실제 공급자, 사용자 설정, 등록 문서는 사용하지 않았다.
