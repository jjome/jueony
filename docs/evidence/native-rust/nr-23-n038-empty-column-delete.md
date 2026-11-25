# NR-23 N038 빈 열 삭제 기록

기준 8bb5cf0ff. 기존 A038 안전 포트로 선택 열 전체가 비어 있고 한 열을 삭제할 수 있는 표만 지원한다. 기존 스키마 16의 열 삽입 레시피와 같은 대상·정규화 지문을 사용하는 별도 스키마 17 명령을 저장한다. 같은 형식 사전 사본에서 삭제 후 재열기를 확인하고, 실제 업무 메뉴에서 선택 셀, 삭제 열, 변경 전후 크기를 표시한다. 편집 직전 업무 기록, 탭, 리비전, 셀, 문서 형식, 바운드 원본 파일 신원, TSF와 작업 폴더 편집 보호를 다시 확인한다. 삭제 기록 게시 실패는 기존 G088 편집 트랜잭션에서 원복된다.

오프라인 Windows GNU 캐시로 전용 build/rhwp-wrap/nr23-n038-delete-column의 lib.ps1, probe.ps1, bin.ps1을 실행했다. column-probe.exe --test-threads=1 --nocapture에서 기존 삽입과 새 삭제 표적 2개가 통과했다. 두 형식에서 내용이 있는 열과 다른 셀 거절, 합성 게시 오류 시 문서·기록·Undo 보존, 재실행 및 저장·재열기 후 다른 열의 원문과 새 격자를 확인했다. probe-run.log.

editor-tests.exe에 각각 --include-ignored --test-threads=1 --nocapture를 사용했다. native_empty_column_delete_macro_records_replays_and_undoes, native_simple_column_macro_records_replays_and_undoes, native_simple_row_macro_records_replays_and_undoes 모두 통과했다. 새 Win32 표적은 HWP·HWPX 기록/재생 취소, 같은 바이트의 외부 파일 교체, 기록 파일 게이트의 공유 위반(Win32 오류 32), 정상 기록과 재생, 원본 바이트 보존, 한 Undo, 같은 형식 재열기를 확인했다. 로그는 표적명.log이다. 작업 폴더 잠금은 기존 편집 정책 경계를 재사용한다. 빈 행 삭제 레시피와 모델 전송은 이번 범위에서 구현하지 않았다.
