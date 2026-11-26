# NR-02 R04 인라인 PNG 선택 지문 조회

후속 후보 `d86c9416aa0abf4da1e52f5f3cc70d7687ab1faa`. `StoredPictureSelection::capture`는 버전과 본문 소유 주소를 내부 조회에 넘긴다. 어댑터가 기존 PNG 검사와 인라인 확인을 한 번 수행해 PNG 지문 및 HWPUNIT 치수만 반환한다. 오래된 문서는 `DocumentChanged`, PNG 조회 및 인라인 검사 실패는 `InvalidEntry`로 유지했다. 저장 DTO·스코프·파일 지문·복원 비교는 수정하지 않았다. 자르기 전용 조회의 추가 제약은 선택 저장에 적용하지 않았다. 새 공개 API는 없다.

Windows GNU Rust 1.93.1, 기존 공식 257 의존성 읽기 전용 입력에서 일반 라이브러리, 격리 라이브러리, 격리 앱 시험의 `--emit=metadata`가 각각 종료 0이었다. 명령과 로그는 `build/rhwp-wrap/validation-d86c9416a-inline-picture`에 있다. 새 실행 파일 링크와 HWND 실행은 하지 않았다.

동일 형식 HWP·HWPX의 후속 정확 표적은 `native_inline_picture_highlight_restores_only_exact_saved_files` 및 `picture_boundary_restarts_only_the_last_explicit_owner`다. 이들은 원본과 변경본, 업무·다른 탭 및 같은 PNG를 사용하는 인접 도형의 정확한 소유자 선택을 각각 검증한다.
