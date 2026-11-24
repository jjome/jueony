# A043 합성 OpenAI WinHTTP 및 별도 편집 승인

기준 5989e4a6. 모델 loopback과 비활성 데스크톱 두 시험 기능이 켜진 경우에만 기존 OpenAI WinHTTP의 단일 슬롯 전송을 A043에 노출한다. 주소는 127.0.0.1, 키는 합성 값이다. 실제 전송 검토를 취소하면 승인 객체가 없고, N045 읽기 오류는 같은 전송 함수에서 소켓 연결 전에 반환한다. 허용 경로에서는 요청에 합성 프롬프트와 슬롯 0 스키마만 포함됨을 확인했다. 문서 본문·현재 구역·줄 번호 설정은 로컬에 남는다.

좌표·설정·문서 필드 삽입, 슬롯 타입·값 오류, 중복 호출을 거절했다. 유효한 WinHTTP 응답 뒤에도 실제 Win32 편집 확인창에서 기존값과 제안값을 대조하며 별도 취소 또는 승인이 필요하다. 기존 A043 시험으로 오래된 로컬 캡처·다른 편집기 거절, HWP 변경·손실 변환 거절, HWPX 사본·이웃 구역·원본 보존 및 단일 Undo를 재검증했다.

Windows GNU Rust 1.93.1, 준비 엔진 51a97fdb577378f1, 오프라인 캐시, 폐기 프로필을 사용했다. build/rhwp-wrap/a043-winhttp/editor.exe에 다음 필터를 각각 --include-ignored --nocapture --test-threads=1로 실행했다.

- native_openai_a043_line_numbers_winhttp
- native_line_number_menu_cancels_rejects_and_saves_to_hwpx
- native_openai_a051_subdivision_release_menu
- native_openai_split_primary_release_menu
- native_openai_replace_primary_release_menu
- native_institution_policy_guards_model_menu_dispatch

6개 필터 통과, 실패 0개. A043 WinHTTP 로그 SHA-256 06a2b1a3e7bd2e0b9e217bf0e88d35411f586f72ccce57709edfad820ea9a761. 실제 외부망·서비스·운영 키, 정규 A043 AI 메뉴, 전체 Cargo는 미실행이다.
