# NR-23 N038 빈 행·열 삭제의 마스킹 AI 재생

기준 996913856. 기존 업무 기록 AI 요청에 스키마 17/18의 빈 열·행 삭제를 연결했다. 전송 JSON은 delete_empty_row 또는 delete_empty_column 명령 하나와 슬롯 1만 포함한다. 원문, 표 내용·격자·좌표, 이름, 파일 경로와 지문은 로컬에 머문다. 모델 응답은 고정 계획과 같아야 하고, 별도 편집 승인에 선택 셀·삭제 좌표와 전후 크기를 표시한다.

승인 단계마다 기존 업무·탭·문서 리비전·형식·기록·원본 파일 신원 검사를 재사용한다. 실제 적용 직전 A037/A038의 같은 형식 사본 검사와 엔진의 빈 상태 검사를 다시 거치며, TSF 및 작업 폴더 잠금과 한 Undo 경계가 유지된다. 레시피 스키마 변경이나 새 기록 쓰기는 없다. 별도 기록 저장 UI는 후속 범위다.

오프라인 Windows GNU 전용 출력 build/rhwp-wrap/nr23-n038-masked-delete의 wrapper.ps1, lib.ps1, bin.ps1을 실행했다. editor-tests.exe의 아래 표적을 각각 --include-ignored --test-threads=1 --nocapture로 실행했다. 모두 통과했다.

- n038_table_delete_model_replays_only_the_approved_slot. HWP/HWPX의 행·열 실제 업무 창과 WinHTTP localhost, 전송 취소 시 무접속, 다른 슬롯 거절, 다른 탭과 편집 취소, 편집 승인 직전 같은 바이트의 새 파일 ID 및 상위 폴더 잠금 거절, 정상 재생과 한 Undo, 원본 보호 및 같은 형식 재열기.
- n038_table_insert_model_replays_only_the_approved_slot. 기존 삽입 마스킹 요청 및 명시 워크스페이스 기록 게시 실패 원복.
- native_empty_row_delete_macro_records_replays_and_undoes, native_empty_column_delete_macro_records_replays_and_undoes. 기존 로컬 삭제와 승인·취소, 실제 기록 게시 공유 위반 원복, Undo와 재열기.

로그는 위 출력 경로의 표적명.log이다. 합성 파일과 공급자 localhost만 사용했다.
