# NR-26 55차 Windows 실행 근거

승인 기준 `1e529ba12bd381f0322d1accbd5aac018b185f8f`에 `6b24c9fda..48f560c12`을 순서대로 적용했다. 기존 main의 N016 근거와 중복되는 `17563fb96`만 제외했다. 적용한 20개 stable patch ID가 모두 일치했고 `196dd2437`, `f6bc62aed`를 포함했다. 최초 소스 `4e2b0016bd6fa6c67d259d50855dce84dc891a13` 및 최초 일반/격리 exit 0/101을 보존했다. 최초 격리 오류는 N016 시험 파일 경로 E0583과 B079의 캡처 콜백 E0308이었다. `5207fb0c`에서 시험 모듈 경로·비캡처 콜백과 ignored 자식의 실제 한 건 실행 확인을 추가했다. 다음 격리 오류는 N016 시험의 `SendMessageW` import와 viewport 수치 타입이었다. `46643f79`에서 시험에 한해 Win32 import와 기존 문서 viewport 호출을 사용했다. 제품 경계와 시험 단언을 유지했다.

최초 및 두 번째 격리 타입 로그 SHA-256은 각각 `BD50F71C40F7ED3D7B9A3FBB848C202745D050F36231474699A62B44AF76B10D`, `D9CA920B8314689C9698F9D62DB166641AD8050AE579C5D366F80B43774C4019`다. 실행 소스 `46643f79f8f8a84d576b76190ff5e11fdc9086f0`, 트리 `720dddf7ea8effd389ed9853b5b04f090f15b4ca`, 아카이브 SHA-256 `6EFCAB695A6D982C048F0B816A35FFE71708EB85692993E2C3783B2AFE03396C`. 공식 257패치 `ccf528d99a449241`과 Windows GNU `--release --locked --offline --jobs 1` 사용. 일반·격리 전체 타입, 공식 N016·래퍼, 격리 앱 단일 링크, 기본 lib 순으로 실행했다. 일반·격리 타입 및 앱 링크는 종료 0이다.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 공식 래퍼와 N016 외부 파일 시험(시료 생성 2건 포함) | 11 | 1 |
| 격리 앱 부모 exact | 16 | 2 |
| 기본 lib N009 | 1 | 0 |

N016 공개 소유 시험이 양형식 한 셀·같은값 인접 두 셀의 문서와 소유자 좌표 JSON 8개를 생성했다. G038 생성기는 별도 빈 경로에 혼합 소유 정상·보호 양형식 사본 4개를 생성했다. 두 경로 모두 새 파일을 읽기 전용으로 봉인했고 앱 전후 지문이 모두 일치했다. N016 앱의 부모와 격리 자식은 각각 1건을 실제 실행했다. 양형식 읽기 전용 메뉴·정확한 소유자·이웃 및 오래된 업무/탭/원본 거절이 통과했다. G038 혼합 양형식과 기존 두 리프 래퍼 대조, B079 staged 한 숫자 메뉴·직접 및 ignored 대조도 통과했다.

G035 부모 로그에서 HWP·HWPX 각각 타이머·강제 종료·다른 업무 거절·병합 표 복구를 확인했다. N018 재시작 부모/자식과 오래된 승인 거절, N043 동일 바이트 교체, N029 세로 정렬과 기존 정렬, N032 기록 잠금과 재실행 차단 및 읽기 제어, N011 실제 가져오기, G091 포커스·입력과 Ctrl+Enter가 통과했다. N009는 앱 바이너리와 분리한 기본 lib의 정확 등록 `jueony::n009_formula_read_test::n009_hwp_same_width_refuses_refresh_with_or_without_a_current_file_binding` 한 건에서 세 바인딩 조건의 거절을 확인했다.

| 실패 | 최초 관측 |
| --- | --- |
| N007 disjoint-column 래퍼 | `table_columns.rs:388`, 첫 HWP 표 메타데이터 지문 불일치, 종료 101. 후속 HWPX와 재열기 단언 미확인. |
| N006 격리 앱 | 양형식 승인·편집·거절·재열기·Undo/Redo 단언 뒤 `window_selection_read.rs:862`에서 `WM_QUIT` 발견 단언 실패, 종료 101. 공식 래퍼 plain Hangul 대조는 통과. |
| N032 기존 activity 요약 격리 대조 | `window_agent_candidates_wire_test.rs:461`, 취소 안내를 기대한 위치에 업무 데이터 변경으로 요약 저장을 실패했다는 안내, 종료 101. 별도 busy 및 읽기 표적은 통과. |

원시 경로 `build/nr26/batch55-viewport-fix`. 각 command JSON 및 결과 목록에 정확 등록명, 실행 인수, 종료 코드, 로그 지문이 있다. 생성물별 지문은 `n016-fixtures-before.json` 및 `mixed-fixtures-before.json`에 기록했다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `97DC31BE43F70F33E2F23BB12DB06AB5BAC5B1C89E2F3014689547B670B2F819` |
| wrapper-n016.exe | `A3D5B24334B38F9C584B7A66FA82239692AC3C769EE10DEA2A3061CB7D3BA72E` |
| wrapper-lib.exe | `59352C9A6FA99D3A99275E2699E09AA8BFB085C5C20D36ACBB9D74BCFC272C6D` |
| optional-default-lib.exe | `B4C4C0F1D8F72DEABE72A90E035E8E6A4200A82687CD2D0139008464EE05F9B6` |
| app-results.json | `E4C70A8E35761F43A7340075A46E374BD53297C824583AEC8C376401AC4285C2` |
| wrapper-results.json | `BA544EA756939876BCEBCABF607C77E52DC68B4FC5937684CB7542C87827C80D` |
| non-app-results.json | `E3DDDA3E94F38E753B119755B5432CA6F81E71266E46817D65285FEC7A85FDBD` |

기존 ZIP, 54차 근거와 이전 실패 로그를 포함한 4,392개 경로, 기존 시료 60개, 새 시료 12개의 전후 SHA-256이 일치했다. 사용자 자료·계정, 실제 외부 모델, 운영 설치, 한글 2024 및 물리 장치는 사용하지 않았다.
