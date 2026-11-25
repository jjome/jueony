# NR-12 A033 단순 셀 문단 가운데 정렬

기준 `4a4e16c9587dc7f05878b4e9d50d5ea248117144`. 1816은 기준 및 작업 시점 로컬 main에서 비어 있었다. 한 쪽의 2×2 비병합 본문 표에 있는 비어 있지 않은 단일 문단·단일 글자 모양 셀에서만 **가운데**를 제안한다. 앱이 선택과 사용자 입력을 고정하며 N045 승인 후 보내는 내용은 고정 지시와 슬롯 0으로 제한한다. 별도 편집 승인과 다시 확인한 탭·셀·리비전·형식·파일 지문·편집 잠금이 적용 조건이다.

rhwp-wrap은 기존 `apply_para_format_in_cell_native`에 고정 가운데 정렬만 요청한다. 기존 문단 모양 생성/재사용 규칙으로 계획을 계산하고, 결과가 선택 셀 문단·허용된 조판 캐시 이외의 구역·셀·리소스 및 원시 DocInfo 지문을 바꾸거나 쪽/그리드를 바꾸면 트랜잭션을 원복한다. 승인 경로에서 원본 형식의 사본에 적용한 후 저장·재열기와 조판을 비교한다. rhwp 고정 본체 및 원시 바이트 편집은 사용하지 않았다.

## 검증

Windows GNU Rust 1.93.1 오프라인 캐시의 고정 엔진 `2d33cc40da36477e` 패치 해시를 대조했다. 래퍼 표적은 `alignment-final.exe a033_single_cell_alignment_round_trip --nocapture --test-threads=1`로 실행했다. Windows는 `window.exe <표적> --nocapture --test-threads=1`로 합성 입력과 격리 프로필을 사용했다. 모델 메뉴는 실제 격리 HWND와 로컬 모의 WinHTTP로 실행했다.

- `native_openai_a033_cell_alignment_release_menu`에서 합성 두 형식의 입력·전송/편집 취소, 모델 응답의 누락·중복·좌표/임의 정렬 값 거절, 승인한 셀만 가운데 정렬, 이웃·폭/높이·여백·원본, 같은 형식 재열기 및 단일 Undo를 확인했다.
- 제품 서비스 `a033_cell_alignment_rejects_late_lock_and_source_replacement`에서 HWP/HWPX 각각 승인 후 잠금 및 원본을 같은 바이트의 새 파일로 교체하면 실패하고 이전 정렬과 빈 Undo 이력을 유지함을 확인했다.
- 래퍼 표적은 합성 양형식의 실제 수평 이동, 이웃 위치, 대상 텍스트, 그리드 치수·안 여백, 같은 형식 재열기, 잘못된 문단 거절과 체크포인트 복원을 대조한다.
- 정규 릴리스 링크와 실제 공급자는 실행하지 않았다.

## 별도 서식의 지원 가능성

`docs/17-editor-control-implementation.md`의 셀 서식 범위 중 열 너비·행 높이는 기존 A033 치수 포트로 제공한다. 글자 크기와 글자색은 셀 글자 모양 setter 후보가 있으나 각각 새 글자 모양 및 셀 리플로우/글리프·저장 보존 증명이 필요하다. 배경색은 셀 테두리·채우기 리소스의 소유, 공유 정의가 있는 이웃과 HWP/HWPX의 보존을 별도 검증해야 한다. 세로 정렬에는 엔진 셀 속성 `verticalAlign`이 있으나 안전 래퍼에서 대상 셀·문단 조판 변화와 주변 치수/리소스를 대조한 증거가 아직 없다. 이 항목은 별도 후보 범위다. HWP 안 여백의 기존 보호를 유지한다.

원시 로그는 `build/rhwp-wrap/a033-cell-bold`에 있다.

위 래퍼 표적 및 Win32 표적은 각각 종료 0, 1건 통과했다. 같은 실행의 굵기·안 여백·행 높이·열 너비 메뉴 회귀 4건도 각각 종료 0이다. R10 타입 검사 종료 0. 최종 리소스 계획 ID의 서식 일치 검사를 래퍼에 추가해 최종 래퍼 표적에서 다시 확인했다. Win32 하니스는 그 추가 검사를 넣기 직전의 래퍼와 연결했다.
- align-a033_cell_alignment_rejects_late_lock_and_source_replacement.log SHA-256 02eef37c957e003389cdbd0f232d4cebb02d784285c144a0da3dcbc1bbdec2f1
- align-native_openai_a033_cell_alignment_release_menu.log SHA-256 feedf8d5f39ac440e0c967f8cb26bf64adf6f2bf21940b0f8a5f14dc68cc78b0
- align-native_openai_a033_cell_bold_release_menu.log SHA-256 b2702d15e5a16e12f53e8c558e9de6b2d8ffca3cc5d15961d4595540284e0b6a
- align-native_openai_a033_cell_padding_release_menu.log SHA-256 8d799b3dd38bd72d5e8f8eb1f10e585028190f3e2cdef345f69c2734f593a46b
- align-native_openai_a033_row_height_release_menu.log SHA-256 2162c0b1712caed24ec0ea3a63e94538c3e3fe2445f2083c78ff9c2d3e483437
- align-native_openai_a033_width_release_menu.log SHA-256 b3c881d3d0efb7e554b76fd7b329f5fe34af44600be09066a0a7d006cfbdffe9
- alignment-r10-check.log SHA-256 881a3d44ab3f1cba6c683b82adc79ce6c8a182d46e1a322395b87be36fc8c198
- alignment-window-build.log SHA-256 095ce6ce7f045d7afd95affd7f29a86f3c7b759ec7d8cd757e4c0251b5538850
- alignment-wrapper-final-test.log SHA-256 e13a17e33e969503d88d4e175643208bf5fdf998269491841caf080355a5933d
