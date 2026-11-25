# NR-12 A033 단순 셀 세로 정렬

기준은 `733cc726d429e612281b665f09aafc61e49641af`다. 메뉴 1817에서 위·가운데·아래를 지정하면 파일 이름, 셀 주소, 현재와 제안 값이 별도 확인창에 표시된다. 적용 전 탭·쪽·셀·버전·원본 지문·편집 잠금을 다시 확인한다. 이 메뉴는 로컬 검토로 동작한다.

한 페이지 본문 2×2 비병합 표의 단일 문단·단일 글자 모양 셀에만 적용한다. 기존 엔진 `set_cell_properties_native` 호출과 래퍼의 원자 편집·표 모델·리소스 보존 가드를 사용한다. 대상 셀의 세로 속성만 달라지며 전체 격자의 표시 위치와 너비·높이를 비교한다. HWP와 HWPX의 같은 형식 사본을 확인 전에 재열어 값과 조판을 대조한다.

Windows GNU Rust 1.93.1 및 256패치 엔진 캐시 `b6aa318a7e40efc6`를 사용했다. 시험 출력은 독립 작업트리의 무시 경로 `build/rhwp-wrap/a033-cell-bold`에 있다. 모든 표적에 `--nocapture --test-threads=1`을 사용했다.

- `vertical-wrapper.exe a033_cell_vertical_alignment_same_format_and_position` 종료 0. HWP·HWPX 위/가운데/아래 동형식 재열기, 대상의 세로 기준선 순서, 가로 위치·이웃·표 격자 보존, 체크포인트 복원 후 바이트 동일 확인. 로그 SHA256 `2dc2411cf2169cb430927c114cd062fef104b04c9e425db27a69d853e120e3f5`.
- 정확한 소스의 Windows 에디터 RLIB와 `--test` Win32 바이너리 링크 종료 0. 링크 로그 SHA256 `6f2169560243d9c04b70c8f076765acce8289f390ad064e7efc7e63bd415c7ba`.
- `window.exe native_a033_local_cell_vertical_alignment` 종료 0. 격리 HWND의 1817 입력/별도 확인에서 양형식 세 값의 취소 및 승인, 동형식 사본 재열기, 표시 기준선·가로 위치·표 격자·이웃 보존, 원본 바이트 및 단일 Undo 확인. 로그 SHA256 `f6f4981428c37b423135c364b5c7e28255b953289f5e4a1454dc2cbd49f3405d`.
- `window.exe native_openai_a033_cell_alignment_release_menu` 종료 0. 1816 가로 정렬 로컬 모의 응답 회귀. 로그 SHA256 `830e017ff6b8029475988265a916f9a1f73fff6685ba5184a8d44eba2b23a6ef`.
- `window.exe win32_menu_ids_match_only_genuine_menu_commands` 종료 0. 1817 및 기존 번호 매핑과 고유성. 로그 SHA256 `8a6782f9a88c508bbbc5c71addaf8199b6b0814a9982b0673ec26aff347d2c26`.

배경색, 독립 한글 앱, 외부 공급자, 정규 설치 패키지는 미실행이다.
