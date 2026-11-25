# NR-23 N039 일반 본문 한 줄 기록

기준 69c9f01e. 업무 매크로의 본문 한 줄 입력 기록은 선택이 없는 일반 본문 캐럿을 잡고, 기존 단일 줄 Win32 입력창에서 직접 입력·붙여넣기한 문자열을 그대로 받는다. 승인 창에서 대상과 결과를 확인한다. 유효한 UTF-8 경계, 일반 본문 주소, 표 제외, UTF-8 16 KiB 및 제어 문자·줄 구분자 금지를 확인한다. 기존 탭 인접 한 글자 및 선택 치환은 기존 경로를 유지한다.

기존 단일 범위 스키마 1, 실제 적용의 파일 신원·업무 보호 및 Undo, JSON과 마스킹 AI 흐름을 사용한다. 모델 계획에는 insert와 슬롯만 담긴다. 원문과 바이트 위치가 같은 캐럿이어야 새로 승인할 수 있다. 새 기능은 명시 메뉴 기록이며, 평상시 타이핑이나 붙여넣기를 자동 수집하지 않는다. 여러 문단·특수 영역 및 기존 두 줄 레시피는 별도다.

오프라인 Windows GNU에서 아래 6개 표적을 각각 실행해 모두 통과했다. 재현 스크립트와 로그는 build/rhwp-wrap/nr23-n039-single-line에 있다. 소형 표적은 lib.ps1과 probe.ps1 다음 single-line.exe --test-threads=1 --nocapture로 재현한다. 격리 Win32는 bin.ps1 뒤 editor-tests.exe <표적> --include-ignored --test-threads=1 --nocapture를 사용한다.

- plain_line_at_three_carets_replays_through_json_and_masked_ai. HWP·HWPX 문단 앞·중간·끝, 한글·보조 평면, 원문 변경 거절, 로컬 JSON 교환, 단일 insert 슬롯 모의 응답, 승인 재생, 원본·이웃 문단 보존, 한 Undo와 같은 형식 재열기. 실제 글줄의 높이·글자 모양을 일반 입력과 대조했다. 문단 맨 앞의 기본 문자 모양 상속도 일반 입력과 같다. run-final.log.
- native_plain_line_recording_reads_literal_text_and_replays. 실제 Win32 메뉴에서 한글·보조 평면·달러가 포함된 리터럴 입력, 승인 취소, 기록/재생, 원본과 새 사본 재열기. 시험은 격리 대화상자의 편집 컨트롤에 입력 값을 공급했으며 시스템 클립보드에는 쓰지 않았다.
- native_tab_adjacent_single_delete_keeps_tab_and_character_format, native_final_two_line_macro_library_records_atomically, native_manual_json_exchange_replays_in_both_formats, n039_manual_macro_model_uses_masked_payload_and_separate_approval. 기존 탭, 두 줄, 선택/정렬 JSON 및 실제 localhost 승인 경계 회귀. 새 insert 요청의 응답은 첫 소형 표적에서 모의 공급했다.
