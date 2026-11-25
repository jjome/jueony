# NR-23 N038 단순 표 오른쪽 빈 열 기록

기준 a8631bc8. 기존 빈 행(14), 셀 텍스트·사각형 레시피와 진행표를 확인했다. 새 업무 메뉴는 선택 셀 오른쪽에 빈 열 한 개를 넣는 기존 수동 열 추가만 호출한다. 새 스키마 16에는 셀의 표 주소·행·열·문단, 형식과 전체 정규화 인코딩 원본 SHA-256을 저장한다. 원문·격자·치수가 같아야 재생할 수 있다. 같은 형식 사본의 사전 편집·재열기 결과로 승인 창에 셀 좌표, 목표 열과 전후 치수를 표시한다. 승인 후 업무·기록·탭·리비전·셀·형식·원본 파일 신원·TSF 및 기존 편집 정책을 재검사한다. 기록 게시 실패는 G088과 같은 트랜잭션에서 원복한다. 기존 로컬 스키마와 행·셀·사각형 메뉴는 유지한다.

오프라인 Windows GNU의 build/rhwp-wrap/nr23-n038-column에서 lib.ps1, bin.ps1을 실행했다. editor-tests.exe의 아래 표적을 --include-ignored --test-threads=1 --nocapture로 각각 실행했다.

- native_simple_column_macro_records_replays_and_undoes. HWP·HWPX에서 기록/재생의 승인·취소, 검토 중 같은 바이트의 다른 파일 ID로 교체 거절, 원본 보호, 단일 Undo와 같은 형식 사본 재열기. run.log.
- native_simple_row_macro_records_replays_and_undoes와 native_manual_json_exchange_replays_in_both_formats. 기존 행 스키마 14와 본문/정렬 스키마 1·7·15의 읽기 및 재생.
- probe.ps1 뒤 column-probe.exe --test-threads=1 --nocapture. HWP·HWPX 다른 셀 거절, 합성 게시 실패의 문서·Undo·기록 무변경, 정상 재시도와 기존 셀 문구를 보존한 2×3 격자·빈 열·재열기. rollback.log.

다음 좁은 후보는 기존 안전한 빈 열 삭제 포트의 기록이다. 열 전체가 비어 있다는 검증과 정확한 삭제 열 고정을 승인에 묶어야 한다. 넓은 개체 작업과 AI 전송은 이 후보 범위 밖이다.
