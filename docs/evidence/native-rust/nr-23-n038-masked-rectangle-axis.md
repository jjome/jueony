# NR-23 / N038 사각형 한 축 기록의 마스킹 승인

기준은 `ae782c0c842dfd6a7430da40e1c1f9b1180b74e2`다. 업무 매크로 목록에서 기존 스키마 13 사각형 한 축 기록을 AI 재생 또는 AI 재생과 기록 저장으로 실행한다. 대상은 원래 수동 레시피가 지원하는 직접 본문 사각형과 검증된 한 축이다. 별도 저장의 기존 이름 보호와 새 정의를 먼저 만들 때의 명시 확인 및 취소 경계를 그대로 사용한다.

요청은 `{"steps":[{"command":"resize_rectangle_axis","slot":1}]}`이고 모델 응답은 명령과 슬롯이 같은 계획만 허용한다. 문구, 파일, 경로, 개체 주소, 축, 치수와 지문은 로컬에 남는다. 편집 승인에는 쪽·구역·문단·사각형 번호, 실제 축과 전후 HWPUNIT, 선택한 경우 별도 기록 이름을 표시한다. 업무·탭·리비전·형식, 활성 편집기 및 선택, 원본 파일 바인딩, 같은 형식의 저장 내용 지문과 TSF 상태를 기존 경계로 다시 검사한다. 선택 저장은 기존 G088 편집·게시 트랜잭션을 사용한다. 수동 재생, PNG 및 표 기록의 저장 스키마를 유지한다.

## 재현

전용 작업트리에서 `build/rhwp-wrap/nr23-n038-rectangle-ai`의 `wrapper.ps1`, `lib.ps1`, `bin.ps1` 순서로 오프라인 표적을 빌드한다. 기존 `nr23-n038-cell-ai`의 스크립트에 출력 디렉터리 이름만 바꿔 준비 엔진과 Gitoxide 아카이브를 재사용했다. 엔진 캐시의 패치 수는 256, 준비 소스 ID는 `2d33cc40da36477e`, 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 기준에 이미 포함된 셀 세로 정렬 포트 때문에 래퍼만 현재 소스에서 다시 빌드했다. 래퍼 SHA-256은 `029277CF1FE44E2AC9B2DF26712D51E68F5ED7DCD72DDB3A25F4AD9D13C63245`다.

격리 Win32 데스크톱에서 `editor-tests.exe <표적> --include-ignored --test-threads=1 --nocapture`를 실행한다. 사각형과 PNG 표적은 같은 승인 하니스를 사용한다. HWP 너비, HWPX 높이를 검사하며 다른 축, 개체 소유자, 기점, 채움, 선과 본문 텍스트 런의 조판·서식이 재열기 후 같아야 한다. 전송 거절에는 localhost 접속이 없고, 잘못된 응답이나 편집 취소, 승인 도중 선택 해제·동일 바이트 파일 교체·상위 폴더 보호·TSF 조합 또는 기록 게시 잠금 시 새 편집과 기록이 없어야 한다. 편집만 실행할 때 새 업무 기록이 없음을 비교한다. 편집과 저장을 함께 승인할 때 원본, 생성된 레시피, 같은 형식의 재열기와 단일 Undo를 검사한다.

## 회귀 결과

같은 제품 코드의 첫 표적 빌드에서 `n038_model_png_save_preserves_picture_and_approval_boundaries`(7.33초), `n038_model_cell_save_preserves_flat_table_and_approval_boundaries`(13.78초), `n038_model_table_save_ui_publishes_edit_and_recording_together`(12.33초), `n038_table_delete_model_replays_only_the_approved_slot`(16.39초), `native_rectangle_axis_macro_records_and_replays_both_formats`(3.63초)가 통과했다. 각 표적의 로그는 이름과 같다. 처음 사각형 AI 표적은 원본이 두 쪽인 기존 시료를 한 쪽으로 가정한 단언에서 멈췄다. 시료와 제품 코드는 그대로 두고 재열기 전후의 쪽 수를 대조하도록 수정했다.

최종 `editor-tests-final.exe n038_model_rectangle_axis_save_preserves_shape_and_approval_boundaries --include-ignored --test-threads=1 --nocapture` 통과(9.93초, `rectangle-final.log`). HWP 원본과 사본은 각각 6,656바이트, HWPX는 각각 8,687바이트였다. HWP 너비 7200→7500과 HWPX 높이 3600→3900에서 반대 축, 소유자·위치·채움·선, 전체 쪽 수와 사각형이 있는 쪽의 텍스트 런이 보존됐다. 두 저장 선택, 승인 취소 및 주입한 게시 게이트 공유 위반이 모두 예상대로 동작했다. 새 이름을 먼저 만드는 확인 UI는 기존 구현을 그대로 사용하며 이 검수에서는 이미 있는 빈 정의를 대상으로 삼았다. 실제 공급자, 실제 사용자 서류와 프로필, 전체 릴리스 패키지는 실행에 사용하지 않았다.
