# NR-23 / N038 인라인 PNG 크기 기록의 마스킹 승인

기준은 `e0ef687eed8d39e20ea462edeb362e14c860ea95`다. 업무 매크로 목록의 기존 AI 재생과 AI 재생 및 기록 저장에서 스키마 10의 인라인 PNG 크기 기록을 선택할 수 있다. 지원 대상은 기존 PNG 레시피가 허용하는 1쪽 문서의 단일 본문 인라인 PNG다. 전송은 `{"steps":[{"command":"resize_inline_png","slot":1}]}` 한 건이며 응답은 같은 명령과 슬롯만 허용한다. 그림 바이트·해시·주소·치수·원문·파일 경로 및 업무 기록 이름은 로컬에 남는다. 편집 승인에는 구역·문단·개체 위치, 변경 전후 치수의 정확한 HWPUNIT 값과 사용자가 요청한 별도 기록 이름을 표시한다.

기존 포트에서 선택 주소·문단 원문·PNG SHA-256·변경 전 치수를 검증한다. 활성 업무·탭·편집기·리비전·파일 형식 및 원본 파일 바인딩은 승인 경계에서 다시 확인한다. 쓰기 보호 및 TSF 준비 검사를 재사용한다. 업무 기록 저장을 선택하면 기존 G088 트랜잭션이 편집과 게시를 함께 처리한다. 저장 스키마와 기존 수동 PNG 메뉴는 유지된다.

## 재현

Windows GNU 오프라인 캐시(패치 256개, 준비 소스 ID `2d33cc40da36477e`, 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`)와 기존 검증의 `librhwp_wrap.rlib`를 사용했다. 출력은 전용 작업트리의 `build/rhwp-wrap/nr23-n038-png-ai`에 있다. 이 작업의 래퍼 SHA-256은 `451FC334470100AD4C0FEAE44C50BF189B205E7DC54CB35FA919D4F92FF57C2A`다. 인접 `nr23-n038-cell-ai`의 `lib.ps1`, `bin.ps1`, `delete-save.ps1`에서 출력 폴더 이름을 바꾸고 기존 래퍼와 Gitoxide 의존성을 복사한 뒤 같은 작업트리 루트에서 실행한다. 빌드 로그는 `lib.log`, `bin.log`, `delete-save-build.log`다.

`editor-tests.exe <표적> --include-ignored --test-threads=1 --nocapture`를 격리 Win32 데스크톱 권한으로 실행한다. PNG 표적은 합성 HWP/HWPX로 전송 취소·편집 취소·다른 슬롯 응답·선택 해제·같은 바이트의 원본 파일 교체·상위 보호·TSF 조합·게시 파일 잠금과 정상 재생 및 게시를 검사한다. 각 실패에서 문서 리비전·원본 바이트·새 기록을 검사한다. 성공은 같은 형식의 새 파일을 다시 열어 원문·PNG 바이트·치수를 비교하고 한 번의 Undo로 이전 치수를 복구하는지 검사한다. 표적이 시료 크기와 전체 실행 시간을 로그에 남긴다. 실제 공급자·사용자 프로필·사용자 문서는 사용하지 않았다.

## 실행 결과

- 최종 후보의 `n038_model_png_save_preserves_picture_and_approval_boundaries` 통과(4.80초, `png-final.log`). 합성 HWP 원본·사본은 각각 13,312바이트, HWPX 원본 8,747바이트와 사본 8,787바이트였다. 게시 게이트 공유 위반은 형식별로 한 번씩 발생했다.
- 동일 제품 연결의 최초 빌드에서 `n038_model_cell_save_preserves_flat_table_and_approval_boundaries`(13.24초), `n038_model_table_save_ui_publishes_edit_and_recording_together`(9.47초), `n038_table_delete_model_replays_only_the_approved_slot`(14.81초), `native_png_resize_macro_menu_preserves_picture_and_history`(1.74초) 통과. 각 로그는 표적 이름과 같다. 최종 빌드에서는 PNG 승인 치수를 기존 수동 메뉴와 같은 HWPUNIT 표시로 바꾸고 PNG 테스트에서 저장된 정의 동등성과 시료 크기 출력을 추가했다.
- 최종 라이브러리에서 독립 `delete-save.exe --test-threads=1 --nocapture` 통과(1.01초, `delete-save.log`). 합성 응답으로 기존 빈 행과 빈 열의 삭제·별도 업무 기록 저장 및 Undo를 HWP/HWPX에서 확인했다.
- PNG의 별도 저장 없는 AI 실행 버튼, 사각형 한 축, 전체 앱 릴리스 패키지는 이번 실행 범위에 포함하지 않았다.
