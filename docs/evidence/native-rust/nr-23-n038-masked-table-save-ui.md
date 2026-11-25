# NR-23 N038 AI 재생과 별도 업무 기록 저장

기준 d828b3cce. 업무 목록에 AI 재생과 기록 저장을 추가했다. 선택한 빈 행·열 삽입 또는 삭제 레시피에서 같은 업무의 기존 정의 이름을 입력할 수 있다. 새 이름은 별도 확인을 거쳐 기존 정의 저장 규칙으로 빈 정의를 먼저 만든다. 이후 전송이나 편집을 취소하면 이 빈 정의는 남고 기록과 문서 편집은 생기지 않는다. 기존 업무 기록 AI 요청 버튼으로 기존대로 재생만 할 수 있다.

저장 대상은 전송 전에 로컬에 고정하고 최종 편집 승인에 표시한다. 모델은 명령과 슬롯만 받는다. 대상 정의의 정확한 내용과 기존 기록 충돌을 정의 잠금 아래 확인한다. 편집은 기존 문서 권한·대상·바인딩 검사와 G088 게시 트랜잭션을 사용한다. 정의가 바뀌거나 게시가 실패하면 문서와 Undo는 원복된다. 기존 기록은 덮어쓰지 않는다.

오프라인 Windows GNU 격리 러너는 build/rhwp-wrap/nr23-n038-ai-save의 wrapper.ps1, lib.ps1, bin.ps1로 재현한다. editor-tests.exe에 각 표적과 --include-ignored --test-threads=1 --nocapture를 전달했다.

- n038_model_table_save_ui_publishes_edit_and_recording_together 통과. HWP/HWPX의 빈 행과 빈 열 삽입, 기존 정의·승인한 새 이름, 실제 Win32 메뉴와 WinHTTP localhost, 전송 취소 시 무접속, 편집 취소, 승인 뒤 잠긴 기록 게시 게이트의 실제 공유 위반 오류 32, 무변경 복구, 정상 저장·한 Undo·같은 형식 재열기 및 원본 바이트 보존을 확인했다.
- n038_table_insert_model_replays_only_the_approved_slot 및 n038_table_delete_model_replays_only_the_approved_slot 통과. 기존 AI 재생, 이름 충돌의 편집 원복, 원본 파일 교체 및 작업 폴더 잠금, 기존 삭제 재열기와 Undo를 재확인했다. 새 별도 저장 버튼을 통한 삭제 조합은 독립적으로 실행하지 않았다.

로그는 각 표적명.log에 있다. 다음 표 범위는 이미 지원되는 단순 셀 편집의 마스킹 요청 확대다. 개체에서는 기존 단일 PNG·사각형 한 축 레시피가 독립 후보이며, 복합 개체와 편집 명령의 일괄 실행은 별도 범위다.
