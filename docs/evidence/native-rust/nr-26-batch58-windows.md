# NR-26 58차 Windows 실행 근거

승인 main `641d12043`와 준비 기준 `5defcf28c`의 앱·엔진·스크립트 차이가 없음을 확인했다. 준비 소스 `5c6f5ebe703e2090d46f0e81526b1c4f2a4ba4ba`, 아카이브 SHA-256 `754B623E5B14AA10A46D430DE0D0F8BAE74A17B988675773DE7109E9E68A9487`의 첫 격리 전체 타입은 exit 101. G091 시험 함수의 `Result`가 Windows 별칭으로 해석되면서 E0107과 연쇄 오류 14개가 발생했다. 최초 `build/nr26/batch58/type-isolated.log` SHA-256은 `CF4B03BFDB69610328C109210D01F32390969F1ACB29AA2B2E770F246F5F1CDE`다.

시험의 반환형만 `std::result::Result`로 명시한 실행 소스 `9ce13f42c085d67a836e720c5dd1ba8d71dafde9`, 트리 `928ca0031e70e0e2650c6b0a8f7ab4ff39b3b98a`, 아카이브 SHA-256 `ECC098E67DAF8DC32D58A7EB962CEC5C10881BBEE9C62E67992F63E4EC82E13C`. 공식 257 `ccf528d99a449241`, Windows GNU `--release --locked --offline --jobs 1`, 비경합·메모리 gate. 격리 전체 타입 → 일반 전체 타입 → 공식 래퍼 → 격리 앱 단일 링크 및 exact → 기본 lib 순으로 실행했다. 타입과 앱 링크는 종료 0이다.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 부모 exact | 22 | 2 |
| 공식 래퍼 lib와 날짜 외부 파일 시험 | 8 | 2 |
| 기본 앱 lib N010 | 1 | 0 |

N044 양형식 모달 전·중 새 체크포인트와 새로고침 후 폐기 및 기존 대조가 통과했다. N020은 HWP/HWPX 바인딩 후 owner와 Escape·Enter·Tab을 확인했고, 부모/ignored 자식 각각 한 건 통과를 로그로 확인했다. N015 단일 수식의 새 창·강제 재시작, 사본/업무/같은 식 이웃 거절, 그림 쌍 대조가 통과했다. writer와 probe 등록이 있고 부모가 합성 프로필과 writer 중단 이후의 probe 성공을 검증했다. N010 요일 날짜와 보호 대조, N022 PDF 키 우선순위, G091 typed 합성 scope 및 실제 WM_CHAR 대조, N016 읽기·동명 파일 교체 대조도 통과했다.

| 실패 표적 | 최초 관측 |
| --- | --- |
| G113 HWP·HWPX 한글 앱 두 건 | `window_body_font.rs:775`에서 `End` 후 문자 입력이 각각 `A한글ZB`, 기대 `A한글BZ`였다. 앞선 보호·메뉴 적용·저장·Undo/Redo 및 재열기 단언을 통과했다. 이 뒤의 원본·셀 제어는 두 실패에서 미도달이다. 기존 HWP Latin·HWPX 슬롯 앱과 한글·라틴 공식 래퍼 증명은 통과했다. |
| N007 HWP `--exact --ignored` | `table_columns.rs:522`에서 재열기 표 메타데이터 불일치. `raw_ctrl_data` 말미 0바이트 4개가 늘고 seal이 바뀌었다. |
| N007 HWPX `--exact --ignored` | `table_columns.rs:529`에서 재열린 셀 (0,2) 지문 불일치. 원시 문단 `raw_header_extra`에 3→4가 관찰됐다. |

새 N007 짧은/명시 HWP 헤더 독립 exact는 `--ignored` 한 건으로 통과했다. 기존 형식별 실패는 원문과 보호 단언을 유지했다. 전체 실행기 exit 1은 앱 실패를 반영하며 개별 래퍼 101 두 건을 별도로 집계했다.

원시 루트 `build/nr26/batch58`, `build/nr26/batch58-result-fix`. 정확 명령, 종료 코드와 stdout/stderr 지문은 command JSON 및 다음 결과 목록에 있다.

| 증거 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `348F7DCD3B9E219F6DF5B2A1066B6953BED74BDA4EF2CA74E529F0A9FD8A6FC3` |
| wrapper-lib.exe | `C0FC09A07904AE98B3092F7BDD918E953EE93E66BF1537CE8D4532569004A3BE` |
| wrapper-dates.exe | `791D9760E267BFD2949A217B312625F48F146E58EE06D53BD6294153EF36BA35` |
| optional-default-lib.exe | `9F537BA2A3A400BD321294AA0F28C885E5C5C05F3FEA7A874D4D9786850DCEDB` |
| app-results.json | `896B26FF8380CA43BF1912AF9ADDA5C9BC1E970A13152FDC1752C7FDB9AA211B` |
| wrapper-results.json | `BBD2E1DD4D81BEFF0DDE539CB1FBD6DA0C0333C2077B65E830A542B5DB79DBC3` |
| non-app-results.json | `793D092433538919B46A28DDCD5D374396CFCA2666E60FB1E0344B8AEF9CA4A1` |

새 6cf ZIP과 기존 근거를 포함한 보존 경로 5,012개·기존 시료 88개 및 폐기 사본 16개의 전후 SHA-256이 일치했다. 운영 설치·자료, 실제 외부 제공자 및 물리 입력은 미실행이다.
