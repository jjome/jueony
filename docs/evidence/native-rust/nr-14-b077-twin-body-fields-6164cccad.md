# NR-14 B077 동일 값의 인접 본문 누름틀 편집

기준 6164cccadc154a5a21159a08bb7cbb08a3be6e4c. 현재 본문 누름틀 편집은 검색 선택이나 모호한 위치를 캐럿 소유자로 취급하지 않는다. 실제 메뉴는 모달 반환 후 값이 같아도 현재 문서 버전과 BodyField 전체를 다시 대조한다. 기존 한 필드의 Unicode 편집, 취소, 잘못된 입력 및 빈 필드 재입력은 그대로 두었다. 이번에는 제품 소스 변경 없이 인접 평문 문단에 각각 값이 같은 별도 필드 ID를 둔 경로를 검수 후보로 추가했다.

기존 합성 HWPX의 필드 런을 복제하고 ID·이름을 구분한다. HWP와 HWPX로 저장해 열고, 표시값 검색으로 편집이 시작되지 않는지 확인한다. 검색 결과가 선택되는 경우에도 필드 편집에는 접힌 캐럿이 필요하다. 두 번째 필드의 실제 Win32 메뉴에서 WM_CHAR로 Unicode를 입력한 후 승인 직전에 첫째 필드로 캐럿을 옮기는 경우는 무변경과 Undo 비생성을 단언한다. 같은 메뉴를 원래 소유자에서 승인하면 같은 형식 새 사본에 두 번째 필드만 바뀌어야 한다. 재열기·한 Undo·추가 Undo 없음, 양쪽 문단 및 원본 바이트, 포커스 복귀를 대조한다.

Windows GNU Rust 1.93.1 rustc --test -Zparse-crate-root-only=yes로 수정한 시험 파일 2개 종료 0, git diff --check 종료 0. 원시 로그는 build/b077-twin-body-fields에 있다. #17 대형 슬롯 때문에 새 링크·대형 타입 검사 및 HWP/HWPX HWND 실행은 보류했다. 다른 문단의 지원 단일 필드만 다루며 같은 문단의 여러 필드나 복합 입력 필드를 확장하지 않는다.

정확 표적 window::window_input_field_test::b077_same_value_body_fields_keep_the_captured_menu_owner
