# NR-08/26 정규 설치 GUI의 PDF 내보내기 취소

점검 기준 main `2bb4835e35dc967dd46975e2cc9a060a47b8b53a`, 실행 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치. 기존 설치본의 매니페스트와 실행 파일 지문을 대조했다. [정규 키트 출처와 지문](nr-25-26b3b61d-installed-section-consent.md)

복합 한글 A4 새 작성·표·머리말·양형식 저장과 재열기·PDF 대조는 기존 개발 빌드 근거를 재사용했다. 이번 정규판 검수는 **같은 표 문서를 별도 프로세스로 열고 실제 파일 메뉴의 PDF 내보내기를 취소하는 경계**에 집중했다. [기존 복합 A4 작성 근거](nr-08-nr-26-authoring-pair.md)

이전 A005 엔진 API 시료를 폐기 스크래치에 복사했다. PowerShell에서 제품 고정본의 `Initialize-TestMenu`, `Wait-EditorWindow`와 기존 `Use-Document`를 재사용했다. 각 형식에서 `PDF 내보내기` 메뉴를 실행하고 편집기 소유의 `PDF로 내보내기` 창에 `IDCANCEL`을 보냈다. 두 창이 닫혔고 탭은 하나로 유지됐다. PDF가 생성되지 않았고 편집기 모두 종료 코드 0이다. 원본과 작업 사본의 SHA-256은 아래와 같다.

| 파일 | SHA-256 |
| --- | --- |
| HWP | `a72424b24ea53f5ee98d9ac526d36eb00508d408d0aed434227b4884ecb6a691` |
| HWPX | `82639e6f2e8f3a342b7c8d4abfb2ee02aeb9a27a56a10feffd547d00b0f50e0a` |
| `build/task17/26b3b61d/nr08-export-cancel/run.log` | `488190b87ac4138d5f5bd97b1b1315dd4d26fb6daeaeF96c061f3823d6fffed6` |

초기 시험은 취소 보조 타입을 로드하지 않아 중단됐다. 별도 HWP 저장 승인 탐색에서는 12초 안에 PDF가 만들어지지 않았으며 원인은 확인하지 못했다. 정규 GUI에서 새 복합 문서 작성과 일반 PDF 내보내기 성공은 이번 근거에 포함하지 않는다.

PATH, 설치 앱 등록, Program Files의 해당 공급자 디렉터리, HKLM App Paths 두 위치 및 실행 프로세스에서 한글 2024를 확인하지 못했다. 실제 한글 실행·왕복 비교는 미실행이다. 실계정, 프린터 제출, 환경 설치, 새 빌드, 제품 코드·공용 main·진행 문서·원격 변경은 없었다.
