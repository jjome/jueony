# NR-23 N038 · 한 쪽 인라인 PNG 크기 레시피

기준은 `8d01ef9b`다. 한 쪽 문서에서 유일하게 투영되는 본문 인라인 PNG 한 개의 너비·높이를 바꾸는 명령이다. 기존 PNG 속성의 읽기 및 크기 변경 편집 포트를 사용한다. 대상의 본문 주소, 앵커 문구, PNG SHA-256 및 기존 크기를 검토 전에 대조한다. 0이나 기존 크기와 동일한 값은 기록하지 않는다. 용지 본문 영역, 잠김, 캡션 등의 추가 제한은 기존 포트에서 적용한다.

새 명령의 저장 스키마는 10이다. 기존 스키마와 명령 매핑을 유지한다. 검토 승인에 편집기·문서·리비전을 묶는다. 업무별 저장과 편집 원복에는 G088의 기록 체크포인트를 재사용한다. 문서 버전과 한 Undo는 저장 성공 뒤 확정된다. 업무 양식 사본은 기존 `BusinessForm`의 승인 및 동일 형식 새 경로 저장 계약을 사용한다. 이 범위는 레시피·업무 저장·사본 포트이며, Win32 매크로 버튼은 추가하지 않았다.

## 재현

준비 엔진 `51a97fdb577378f1` 패치 이름과 SHA-256을 대조한다. Windows GNU 오프라인 캐시로 래퍼 및 테스트 바이너리를 다시 빌드한다. 폴더 `build/rhwp-wrap/nr23-n038-png-resize`에 출력과 임시 프로필을 분리한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-png-resize'
& "$out/lib-tests.exe" n038_single_inline_png_resize_recipe --test-threads=1
& "$out/lib-tests.exe" n038_table_row_break_records_and_replays_atomically --test-threads=1
& "$out/editor.exe" native_master_position_recording_menu_round_trip --include-ignored --test-threads=1
& "$out/editor.exe" native_selected_png_resize_modal_recovers_both_formats --include-ignored --test-threads=1
~~~

합성 HWP·HWPX에서 기록 파일 교체 실패, 잘못된 주소·복수 그림·오래된 승인 거절, 업무 격리, 한 Undo, 같은 형식 출력 재열기와 원본·그림 바이트 보존을 검사한다. 정규 설치 패키지 및 한컴 한글 상호운용은 별도 범위다.

Windows GNU 빌드 및 최종 표적 4개가 통과했다. 복수 그림 시료는 지원되는 별도 본문 문단에 합성했다. 작업 트리의 `build/rhwp-wrap/nr23-n038-png-resize/build.log`, `build-lib-tests.log`, `lib-rerun.log`, `win32.log`가 최종 검증 근거다.
