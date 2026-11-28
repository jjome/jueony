# G099 두 문단 각주의 원본·화면·선택 대조

정규 260 `ed7cf5317d29dd09`의 폐기 래퍼 사본에서 직속 루트 각주의 두 문단을 읽기 전용으로 투영했다. 합성 각주의 자동 번호는 분할 축에서 한 칸을 차지한다. 저장 모델의 두 원문과 실제 그리기에서 나온 번호·접미 기호·남은 공백을 대조했다. UTF-16 역선택과 문단 사이 줄바꿈, 원본과 레이아웃 보존도 확인했다.

| 128차 지정 표적 | 확인 결과 |
| --- | --- |
| `g099_rendered_root_two_paragraph_footnote_in_hwp` | 저장·재열기한 HWP의 두 문단 투영과 논리 범위 통과. |
| `g099_rendered_root_two_paragraph_footnote_in_hwpx` | 별도 HWPX의 같은 대조 통과. |
| `g099_two_paragraph_footnote_rejects_extra_opaque_oversized_and_combined_host` | 과다 문단·불투명 데이터·크기 초과·복합 호스트를 거절했다. |
| `g099_mixed_footnote_reverse_selection_rejects_same_name_replacement` | 기존 정규 Win32에서 한 문단 각주의 역선택과 동명 원본 교체 거절을 다시 확인했다. |

지정 표적 각각 실제 1건, 종료 0이었다. Win32는 부모·자식에서 각 1회 실행됐다. 두 문단의 투영은 격리 시험 코드에서 검증했다. 제품에서 읽기 전용으로 여는 경로와 두 문단 선택의 재시작 복원은 후속 범위다.

| 확인 파일 | SHA-256 |
| --- | --- |
| 두 문단 probe 패치 | `30c04a8ab97302b8bace2e05e613093a16082896db246d59c732fa5b4a6d61e9` |
| 래퍼 봉인 EXE | `65f1fa611e5344c615c0fba4ce1f77f08e4b474b3895beeec7cfab60dbb22a267` |
| 래퍼 `combined/actual/results.json` | `0ccd8a2c286ea50b9cea675d37de5705f4350f230dd1557256bf64f972d56aae` |
| Win32 `g099-hwnd-control/actual/results.json` | `88f8762d8c3973b4ea14be1e217496ad501781f67cc111299ec7f413742a431f` |
| 최종 영수증 | `e49ee011fc81b67da2ae46a82f91694c9e33e5092ff2fbf1eb66cb683b42a30a` |

원시는 격리 작업 트리 `build/nr26/batch128-runtime`에 있다. [기존 머리말·꼬리말의 정규 두 문단 보기](nr-18-g099-direct-two-paragraph-win32-candidate.md)
