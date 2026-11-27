# NR-26 57차 Windows 실행 근거

승인 기준 `8ffb019a2ff98758034efda1f6038fed2a8eec55` 위 12개 선형 커밋의 준비 ref `44abbbb476c3ab4c17b49f3042c2b0660be026e8`를 전용 ref에 고정했다. 최초 격리 전체 타입 exit 101은 N020 `window_read_focus_test.rs:43`의 `Paragraph`와 N019 `window_footnote_test.rs:269`의 `SW_SHOWNOACTIVATE` import 누락이었다. 최초 stderr 포함 타입 로그 SHA-256 `E13DFDC7112DEB1B72BDC24574FB673A868C78D47B88A15455B6E3AC44EF7F7F`. 두 시험 import만 수정했다.

실행 소스 `c2dcba99a94a83a35f5169d9b032a014570d7dcb`, 트리 `827c868ea748e64bf47e1d43ac83a1ab7af17f56`, 아카이브 SHA-256 `9AB55A375330E710B59AAD9C5AA672798A51BFDBC7B08080195745E0A77044F1`. 공식 257 준비 엔진 `ccf528d99a449241`, Windows GNU `--release --locked --offline --jobs 1` 및 자원 gate. 격리 전체 타입 → 일반 전체 타입 → 공식 N016 별도 파일 시험 → 앱 단일 링크 → 정확 표적 순. 일반·격리 타입 및 단일 링크는 종료 0이다.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 부모 exact | 28 | 1 |
| 공식 래퍼 `--test cell_endnote_owner` | 1 | 0 |

N044 양형식 조건부 폐기와 같은 ID 새 checkpoint, 정상 폐기·새 프로세스·미확인 저장 대조, N043 최종 검사 전 동일 바이트 동명 교체와 기존 게시 후 교체가 통과했다. N016 공식 파일 시험과 HWND typed 읽기·선택 확인/취소·오래된 소유 거절·원본 지문 대조가 통과했다. N016 및 N044의 관련 격리 자식 로그도 실제 한 건의 통과를 확인했다. N019 본문 미주 양형식과 G099 대조, N004 병합 셀의 동일 문자열·굵기·소유 경계, R10 응답 모델과 동의/정상 포트/읽기 replan, G091 ASCII·완성형 한글 및 Ctrl+Enter, G038 글상자·혼합 양형식이 통과했다.

N020 `window::window_tabs_test::window_read_focus_test::n020_selection_read_modal_keeps_keyboard_and_tab_ownership`의 첫 실패는 격리 자식 `window_read_focus_test.rs:57`의 `view_source().unwrap()`에서 `NoFileBinding`, 종료 101이다. 모달 표시 전이므로 Escape·Enter·Tab 및 탭/모달 소유 검증에 도달하지 못했다. 제품 코드와 단언은 유지했다.

55차 N016 시료 8개와 G038 혼합 4개, 56차 글상자 4개를 별도 폐기 경로에 복사하고 원본 SHA-256과 일치시켰다. 실행 뒤 16개 사본의 지문이 일치한다. N016 새 래퍼 재생성 8개는 앱 입력과 분리해 읽기 전용으로 저장했다. 기존 보존 경로 4,821개와 기존 시료 경로 88개의 전후 지문도 일치했다.

원시 경로 `build/nr26/batch57` 및 `build/nr26/batch57-test-imports`. 종료 코드, 실제 등록명, 명령, 개별 stdout/stderr는 command JSON과 `app-results.json`에 남겼다.

| 증거 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `736F5F4F789D138A0FC8133060F08F240B66FF175D09FC2AC77718493A16874E` |
| wrapper-n016.exe | `1AA2D8AE5C9203A0D7AA493A94A8EE0CCC792D741ECA3E99D82259771BA45F34` |
| app-results.json | `E9A6763AAD7CAAB190C6CB731DE60BE93D5A7728C226C5F5F6ECC1BF8BF8FD43` |
| N016 래퍼 원시 로그 | `F095BEC99C535D7D7231EF5C0B7A08E83CFC0A6B20DEE76911715B9340E540A1` |
| N020 최초 실패 stderr | `0C188C292C040CFFF6E2F1298E48097BB8A13E7A18FCEADE039BE21D21C0191E` |

새 배포 ZIP, 운영 설치와 자료, 외부 계정·모델, 물리 키보드와 보조 장치는 미실행이다.
