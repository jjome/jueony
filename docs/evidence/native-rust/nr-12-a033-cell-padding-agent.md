# NR-12 A033 HWPX 셀 안 여백 Agent 승인

기준 `700ddb1ac3eb1844a1a8bdc6284c3b05f6b692d8`. 1813과 1814의 기존 매핑이 비어 있음을 확인하고 1813만 사용했다. 기존 열 너비 1642, 행 높이 1812, 수동 셀 및 표 기본 안 여백 메뉴를 유지했다. 일반 셀의 직접 글자·문단 서식은 이번에 재사용할 양형식 전용 공개 편집 포트를 확인하지 못했다.

1813은 HWPX 단일 쪽의 단순 2×2 본문 표에서 셀 하나를 캡처한다. 기존 수동 파서로 사용자 로컬 입력 왼쪽·오른쪽·위·아래 값을 고정하고, 기존 안 여백 검토의 크기·동형식 사본·재열기 검사를 재사용한다. N045에는 고정 요청과 슬롯 0만 보낸다. 승인 직후 셀·탭·버전·형식·원본 파일과 잠금을 재확인한다. 편집 확인 후 기존 도메인의 잠금 가드와 Undo 트랜잭션으로 적용한다. HWP는 입력 및 전송 전에 거절한다.

Windows GNU 1.93.1과 고정 256패치 엔진 캐시로 앱 RLIB 및 디버그 시험 하니스를 직접 빌드해 종료 0을 확인했다. R10 shim 메타데이터 검사도 종료 0이다. 아래 표적은 각각 `window.exe <표적> --nocapture --test-threads=1`로 실행했고 각각 1건 통과, 종료 0이었다. A032 표적에는 `--ignored`를 추가했다.

- `native_openai_a033_cell_padding_release_menu`는 실제 격리 HWND 및 로컬 WinHTTP에서 전송·편집 취소, 모델의 누락·임의 값·좌표·중복, 다른 셀·탭, HWP 전송 전 거절을 확인했다. HWPX 사본 재열기·한 Undo에서 선택 셀 네 여백과 이웃 여백·치수·텍스트·원본을 대조했다.
- `a033_cell_padding_approval`는 제품 공통 승인 경로에서 승인 후 잠금과 다른 파일, 다른 셀·오래된 리비전 거절, HWP 보호와 무변경, HWPX 한 Undo를 대조했다.
- G115 `native_word_delete_preserves_exact_body_and_cell_boundaries`와 A032 `native_openai_a032_simple_cell_menu`는 각각 독립 실행으로 회귀를 확인했다.

원시 로그와 스크립트는 `build/rhwp-wrap/a033-cell-padding`에 있다. 실제 공급자와 정규 릴리스는 실행하지 않았다.
- a033_cell_padding_approval.log SHA-256 0e77976120d25e403d5629cf5dc9ca67e488163b44b4678853d0e2c4d8a9a6bc
- build.log SHA-256 33aa6a5829d0b8a263285972e398266ce9683281dd06971da11b7097f29644a9
- native_openai_a032_simple_cell_menu.log SHA-256 aa20cb54418c4ef5f4e7c5ebe2649b9e453635e79cfae63d17d7c4e6407bbf6e
- native_openai_a033_cell_padding_release_menu.log SHA-256 d0175ba73c46679d9404b3e7a2197e17ab5ec7fb8b36095fb20eb0006552c059
- native_word_delete_preserves_exact_body_and_cell_boundaries.log SHA-256 078dfefd41c5c9c912ca08f4f57a6056cb0bfa42beee5acf61ac4e368d125ee6
- r10-check.log SHA-256 881a3d44ab3f1cba6c683b82adc79ce6c8a182d46e1a322395b87be36fc8c198
