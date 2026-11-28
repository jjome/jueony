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

## 130차 실제 메뉴의 두 문단 읽기 전용 보기

현재 표시 쪽의 직속 루트 각주가 정해진 모델·그리기 지문과 일치하는 두 문단이면 기존 각주 메뉴에서 두 문단을 읽기 전용으로 연다. 실제 번호와 화면 글줄을 확인해 텍스트를 표시하며 적용 버튼이 없다. 세 문단 시료는 두 문단 조회에서 거절됐고, 기존 첫 문단 명령을 취소할 수 있었다. 기존 한 문단 각주 경로도 다시 검증했다.

| 정규 260 지정 결과 | 확인 범위 |
| --- | --- |
| 래퍼 3/3 | HWP·HWPX의 두 문단 저장·재열기와 범위 밖 입력 거절. 승인한 두 양성에서 2·3문단 시료 네 개를 폐기 폴더에 생성했다. |
| `g099_root_two_paragraph_footnote_read_only_hwnd_both_formats` | 같은 양형식 시료를 실창에서 열었다. 두 문단은 여러 줄 읽기 전용으로 열리고 입력과 적용이 차단됐다. 세 문단에서는 기존 첫 문단 경로를 취소했다. 탭·본문 캐럿·리비전·쪽·Undo 및 원본을 보존했다. |
| `g099_mixed_footnote_reverse_selection_rejects_same_name_replacement` | 기존 한 문단 역선택의 동명 파일 교체 거절을 실제 Win32에서 대조했다. |

각 표적은 실제 1건, 종료 0이었다. Win32의 두 표적은 각각 자식 프로세스도 한 번 실행했다. 시료 네 개의 바이트 지문이 실행 전후 같았다. 제품의 두 문단 읽기는 연결했고, 두 문단 선택의 재시작 복원은 별도 후속 범위다.

| 확인 파일 | SHA-256 |
| --- | --- |
| 제품 후보 | `91e806a18736497dcf2a1dfe8c1d7a3df864123a053d3af421585836fe0d2980` |
| 래퍼 봉인 EXE | `3621393c81a9e25b4cde53bf4dccfc55e2ce6e301d80bdd24a61a64e07d60330` |
| 래퍼 `actual/results.json` | `040687b4efdb09b811247ca4b9b4a926c90d5ee988d8e90b1447f726f9b907dc` |
| 앱 봉인 EXE | `2d7339016a9c0d0e55d56a446227fa85ab252eea3c2d625037c911da1459664c` |
| 앱 `hwnd/actual/results.json` | `74ec2b9317b63af6c41b6148293b765b31ec174826ca8b13dcda822b384ec855` |

원시 `build/nr26/batch130-runtime/g099`. 앱·래퍼의 통합 파일 11개를 실제 빌드 소스와 대조했다.

## 132차 두 문단 각주 선택의 새 프로세스 복원

정규 261에서 현재 쪽의 직속 루트 각주를 읽기 전용으로 열고, 확인한 경우에만 선택을 저장한다. 업무와 문서 지문, 실제 원본 파일 신원, 각주 소유자·표지·쪽, 두 문단 텍스트와 범위를 검사한다. 선택 파일은 한 문단 각주·미주와 분리하고 공통 원자적 비교 후 저장 경로를 쓴다. 역방향 선택에서 UTF-16 위치를 보존하며 줄바꿈과 문자의 중간 범위는 거절한다.

| 지정 표적 | 확인 결과 |
| --- | --- |
| `g099_two_paragraph_footnote_scope_and_saved_range_are_strict` | 원본 신원·쪽·소유자·텍스트와 범위 확인, 충돌·파손·크기 초과 거절, 원본과 기존 각주·미주 설정 보존. |
| `g099_root_two_paragraph_footnote_selection_restarts_in_both_formats` | HWP·HWPX에서 역선택을 저장하고 새 프로세스에서 복원. 대화상자 취소와 탭 전환은 저장되지 않고, 동명·동일 바이트의 다른 파일에서는 복원되지 않음. 본문 커서·표시 쪽·레이아웃·리비전·이력과 원본 유지. |
| 기존 읽기 전용 두 문단과 기존 혼합 서식 한 문단 표적 | 같은 고정 양형식 시료에서 적용 차단, 세 문단 기존 경로와 한 문단 선택 보호를 다시 확인. |

라이브러리 1건과 실제 Windows 표적 3건이 모두 종료 0이었다. 초기 앱 빌드에서 캡처하는 클로저를 함수 포인터 자리에 넘겨 컴파일이 멈췄다. 자식 시험의 폐기 경로를 콜백 안에서 읽도록 고쳤고 제품 코드는 유지했다. 수정된 앱 소스 다섯 개를 통합본과 대조했다. 세 문단 이상 전체의 재시작 복원과 독립 한글 비교는 후속 범위다.

| 확인 파일 | SHA-256 |
| --- | --- |
| 제품·시험 후보 | `8b4f1daa103148a8a2ec28e048a21ba28d2ed606cbaad1ff8afc6d2ad18a21b3` |
| 자식 시험의 컴파일 교정 | `4179b64b2e9fcf796fdb2d82cc905f51194670233be0d7174d6bb7e703b01238` |
| 라이브러리 `results.json` | `5ea218d5d490a72f4249c478f8b207a647b964450de7366df7abcea6f5a2f008` |
| 앱 봉인 EXE | `ebc7c0bc273d8ae4d9e465ff583438478645b26d885eb991fab72d01537a7aa3` |
| 앱 `actual/results.json` | `d9c67f798bc950316a97e8fcc9ed69da26b6e4144d326867b2516bb2848106c6` |

원시 `build/nr26/preserved-batch132-g099`. 봉인 실행 파일은 격리 작업 트리 `build/nr26/batch132-g099-callback-fix`에 있다.

## 세 문단 각주의 원문과 화면 런 대조

정규 261을 링크한 독립 시험이 봉인 HWP·HWPX의 세 문단 시료를 각각 한 번 읽어 종료 0이었다. 한 쪽의 한 직속 본문 각주 소유자를 확인한 뒤 각 문단의 모든 가시 런에서 scalar 시작과 원문이 이어지는지 대조했다. 첫 공백 한 칸은 각주 자동 번호 `1)`로 표시됐다. 이후 두 문단의 원문과 화면 런은 모두 일치했다.

동일 길이의 다른 원문, UTF-16 보조 문자 및 CRLF 내부 범위, 과다 문단과 불명 데이터는 진단에서 거절됐다. 기존 두 문단 조회는 같은 세 문단 원본을 계속 거절했고 입력 파일은 유지됐다. 세 문단의 제품 조회와 실제 창 선택 복원은 후속 범위다.

봉인 EXE SHA-256 `a92f99f88483f9040dd2103b9a4dfbea4800b3c166dcbd72e73b3bbae5a4353f`, 원시 `build/nr26/g099-three-paragraph-root-footnote-7b93e118/stock261-direct/runtime-receipt.json` SHA-256 `4302f404c9446852351ef010817d5ec8e82934979329351466356349340986fb`.
