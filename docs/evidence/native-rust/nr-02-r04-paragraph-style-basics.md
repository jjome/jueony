# NR-02 R04 저장 문단 스타일 공개 타입

후보 `2cc6bc2c1228be4e186a0380805230dce7206a83`. 공개 `Jueony`의 저장 문단 스타일 조회와 비교는 네이티브 `ParagraphStyleBasics`를 사용한다. ID, 이름, 글자 크기 단위, 굵기, 기울임, 정렬 문자열 및 값 동등성은 기존과 같다. rhwp-wrap 타입의 양방향 변환과 기존 오류 매핑은 어댑터에서만 사용한다. 스타일 갤러리 패키지의 별도 `StyleBasics`에는 글꼴 이름 일곱 개와 pt 단위 크기가 있어 두 타입의 기존 의미를 유지했다. 기존 스타일 활성화·복원 로직 및 PNG 조회 경계는 그대로다.

Windows GNU Rust 1.93.1에서 읽기 전용 257 의존 산출물로 일반 라이브러리, 공개 N011 통합 시험, 격리·루프백 기능의 라이브러리 및 해당 앱 시험을 각각 `--emit=metadata`로 타입 검사했다. 모두 종료 0. 첫 격리 앱 명령은 일반 기능 라이브러리를 참조해 E0599가 발생했으며, 양쪽 기능을 맞춰 통과했다. 새 링크나 시험 실행은 하지 않았다. 원시 명령 및 로그는 `build/rhwp-wrap/validation-2cc6bc2c1-style`에 있다.

정확 후속 실행은 외부 `n011_hwpx_style_copy_reimports_only_with_matching_next_definition`과 Win32 `n013_native_gallery_preview_is_read_only` 및 `n011_hwp_next_style_import_win32_roundtrip_and_reject`다. 외부 표적은 네이티브 반환 타입, 동등성, 충돌 시 `Unsupported` 및 문서 바이트 보존 단언을 포함한다.
