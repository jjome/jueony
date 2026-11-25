# NR-23 N038 · 평면 표 빈 행의 MacroLibrary 연결

기준은 `831fa557`이며 독립 승인 후보 `c9833a45` 위에 연결했다. 기존 목록의 업무 정의에서 표 빈 행 기록 또는 실행을 선택한다. 기록은 현재 셀 다음 행, 재생은 저장된 행 번호를 사용한다. 확인 창의 업무·기록 이름·표 주소와 삽입 위치·예상 크기를 확인한 뒤 활성 탭·형식·업무 리비전·정의 및 현재 셀을 다시 검증한다. 독립 레시피의 원문 지문과 동일 편집기·문서 리비전 확인을 유지한다.

새 단일 명령은 일반 record 파일의 스키마 14를 요구한다. 기존 스키마 1–13 명령은 원래 버전을 사용하고, 별도 두 줄 v1/v2 자료의 형식은 유지한다. 기록 게시 실패는 G088의 편집 체크포인트에서 복구한다. 적용 시 삽입 위치 이후에 있던 캐럿의 행 주소를 이동한다. 버튼 ID 653·654는 기존 대화상자 안에서만 쓴다. 전역 메뉴·진행표·엔진을 변경하지 않았다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-simple-row-ui'
& "$out/lib.ps1"
& "$out/bin.ps1"
& "$out/editor.exe" native_simple_row_macro_records_replays_and_undoes --include-ignored --test-threads=1
~~~

기존 GNU 256패치 래퍼 바이너리를 재사용한다. 합성 양형식의 실제 목록에서 기록·재생 승인/취소, 원본과 기록 유지 및 단일 Undo를 다루는 표적을 추가했다. 실행 결과는 별도 로그에 남긴다.

현재 검증에서 앱 rlib 컴파일과 Win32 하니스 전체의 rustc 메타데이터 검사가 종료 0이었다. 링크는 다른 Cargo 빌드의 실행을 확인해 시작하지 않았다. lib.log와 check.log에 결과가 있다. 앞선 독립 라이브러리 표적 1건은 통과했으며, 이 커밋의 실제 Win32 조작과 v1/v2 UI 재실행은 남았다.

## 6aee1d42 실행 검증

기존 래퍼와 앱 캐시로 Win32 표적만 링크했다. 시작 시 가용 메모리는 6,323,204 KiB였으며 테스트 실행 파일은 170,055,168바이트였다. `bin.log`, `linked-run.log`, `exits.log`, `domain.log`는 위 경로에 있다.

- `native_simple_row_macro_records_replays_and_undoes` 통과. HWP/HWPX 기존 MacroLibrary 기록·재생, 각 검토 취소, 실행 후 Undo 한 번과 추가 Undo 무효, 원본 파일 바이트 보존을 확인했다.
- `reviewed_simple_table_row_round_trips_and_rejects_a_different_table_or_tab` 통과. 기존 독립 바이너리에서 두 형식의 직렬화 및 재열기, 다른 표·탭 거절, 원래 직렬화 바이트 복원을 확인했다.
- 기존 `native_macro_v1_preview_cancel_approve_and_reopen_both_formats`, `native_final_two_line_macro_library_records_atomically`, `native_rectangle_axis_macro_records_and_replays_both_formats` 모두 통과했다. 기존 두 줄 및 사각형 G088 경로의 게시 실패 원복도 포함된다.

새 빈 행 분기에서 게시 실패를 직접 주입하거나 실제 Win32 저장 대화상자로 사본을 저장하고 재열지는 않았다. 새 배포 패키지와 전체 빌드는 수행하지 않았다.
