# NR-23/N038 중첩 표 위쪽 캡션 끝 글자 기록·재생

기준 읽기 전용 후보 `50baf2784c2fe31e234c0a7d13907e74cc7418bd`, 원래 통합 기준 `8db0b589362496b9eae97a7b0ee965a94c011db1`. 스키마 26은 기존 분할 런 위쪽 캡션의 끝 ASCII 영문자 한 개 추가 또는 삭제만 표현한다. 기존 1826 편집은 그대로 사용하며 매크로 목록의 대화상자 안에서도 그 ID를 별도로 사용한다.

같은 업무의 정의를 선택하고 현재 저장 문서에서 대상 중첩 셀을 명시적으로 선택한다. 기록이 없는 정의는 값 입력과 로컬 검토 후 문서 편집 및 업무 기록을 같이 확정한다. 출판 실패에는 기존 `publish_recorded_edit` 체크포인트를 사용한다. 기존 캡션 레시피는 같은 형식·원문·소유 경로·해석 서식·배치가 일치하는 현재 후보만 로컬 검토 후 적용한다. 캡션을 자동 탐색하거나 모델을 호출하지 않는다. 같은 형식 사본을 먼저 다시 열어 읽기 증거가 같은지 확인하고, 기존 RHWP 끝 글자 setter가 보존 검사를 다시 수행한다.

선택·편집기·문서 버전, 탭, 업무와 스레드·정의·레시피, 실제 파일 및 보호, TSF 상태를 적용 직전에 재검사한다. 레시피는 형식, 전후 문구, 문서별 서식 ID를 제거한 소유·서식·배치의 SHA-256을 저장한다. 문서 원본 경로·파일 ID·업무 세션은 저장하지 않는다.

## Windows 실행 근거

Windows GNU Rust 1.93.1과 기존 256패치 오프라인 엔진 캐시를 사용했다. #16 릴리스 receipt 확인 이후 단일 링크로 격리 Windows 테스트 실행 파일을 만들었다. 실행 파일 SHA-256은 `3f4751592163d523ea6928ef38ef20c97995c721458475a28c869e5414626cef`이다. 빌드와 실행 로그는 이 작업트리의 `build/rhwp-wrap/nr23-g088-columns/`에 있다.

각 표적은 실행 파일에 `--exact <표적> --include-ignored --test-threads=1 --nocapture`를 전달해 실행했다.

- `window::window_selection_read::tests::native_n038_records_and_replays_split_top_caption` 1 통과. HWP/HWPX 파일에서 입력·확인 취소, 승인 뒤 동일 바이트 파일 교체와 업무 전환, 공유 모드 잠금으로 인한 레시피 게시 거절 및 Undo 미생성, 정상 기록, 위조 증거·다른 형식·늦은 폴더 보호 거절, 별도 원본에서 재생 승인 후 동형식 사본 재열기와 한 번의 Undo를 검사했다. 원본 두 파일과 기록 바이트를 대조했고 모델 요청이 생성되지 않았음을 확인했다. 로그 `n038-caption-macro-win32.log`.
- `window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval` 1 통과. 기존 1826 직접 편집 및 수직 캡션 승인·Undo/Redo 회귀. 로그 `n038-caption-macro-1826.log`.
- `window::window_form_copy_test::master_line_institution_slot_is_local_and_preserves_fixed_recording` 1 통과. 기존 기관 변수의 대화상자 키보드 경로와 기록 유지. 로그 `n038-caption-macro-library-layout.log`.

읽기 전용 포트의 동일 텍스트·다른 직접 서식/폭과 다른 ID·동등 해석 서식 비교는 기준 후보의 `nested_caption_public_edit_probe`로 검사했다. 전체 앱 테스트와 정규 설치본은 이번 범위에서 실행하지 않았다.
