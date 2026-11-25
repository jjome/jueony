# NR-25/26 a2accde5 정규 설치 전송 동의 취소

검수 기준은 `a2accde5382a138d81f41c4307088345d85df561`과 엔진 `2d33cc40da36477e` 256패치다. 독립 실행기는 이전 정규 검수의 실제 Win32 소유 창과 폐기 프로필 방식을 재사용한다.

작업 01의 `build/rhwp-wrap/package-a2accde5/offline-kit`에서 설치했다. 생산자의 `source.log` 첫 줄에서 제품 SHA를 확인했고 `package-exit.log`는 0이었다. 출처 로그 SHA-256은 `8c6ecdb27678d73305d3fa3361fa3b49ceaa61b5885b0e7c5fa0c8fb2c144489`, 패키지 로그는 `d9e50cc4c515606ab65828999df6f2c5303416436d9387703a9b227ee6a33fe1`이다. 키트와 `build/task17/a2accde5/install-17/Jueony-0.1.0-win-x64` 게시본의 검증 지문이 일치했다.

| 파일 | SHA-256 |
| --- | --- |
| `package.json` | `7d2f0e5cc6a2d8d0025a79f9e06119efc00c5be5d41adf9d686180cf9de8843e` |
| `engine-source.json` | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |
| `jueony-editor-native.exe` | `d6072e4cc1be0478dba7b89b29c9b239ec6dec2deba937665462d73279b452bb` |
| `jueony-doc.exe` | `5cf705a8fa2ff1c462cf93df0926b6848f2f2c051e5a8d8687b4aa5e942a6fe6` |
| `jueony-workspace.exe` | `8244dee4ac98c4f32a4e43b280a44ec99d43d59e450b7b91ff88e07682549998` |

| 대상 | 정규 메뉴와 조작 |
| --- | --- |
| A001 `1663` 새 초안 | 비어 있는 요청란에 합성 요청 한 줄을 넣고 고지에 나타난 요청을 확인한다. |
| A002 `1664` 2~3문단 삽입 | 선택 없는 본문 캐럿에서 합성 두 문단을 입력하고, 외부 고지에는 고정 슬롯 지시만 표시되는지 확인한다. |
| A007 `1665` 표 쪽 나눔 | 첫 번째 본문 표의 AA 셀을 클릭한다. 모드 창에서 ‘나누지 않음’(642)에서 ‘행 단위’(644)로 바꾼 뒤 고정 지시를 확인한다. |

HWP와 HWPX 모두 실제 메뉴 이름과 ID를 대조하고, 정규 소유 창의 외부 전송 동의를 취소했다. 6건의 편집기와 실행기 종료 코드는 모두 0이었다. 한 문서 탭을 보존했고 원본·작업 사본·합성 업무 상태의 SHA-256이 유지됐다. 응답 창이나 키 저장 창과 자격증명 디렉터리는 나타나지 않았다.

| 최종 로그 (각 형식) | SHA-256 |
| --- | --- |
| `consent-1663-{hwp,hwpx}.log` | `c5918fa0ba6ba2420a9843764e9279931b843b295c934544189825342b620313` |
| `consent-1664-{hwp,hwpx}-interior.log` | `447e7e7bcdc682b5bd83047eb8b20eee95d1d83ef0e927e92c4a3647d384a184` |
| `consent-1665-{hwp,hwpx}.log` | `0ec15fa9724ce8a0462aa7ebd186db9cc8d75bf1569b484be9cf3aedfaeede39` |

초기 A002 시도 두 건은 문서 시작의 캐럿에서 로컬 문단 입력 후 본문 범위 거절을 받았다. 최종 실행은 본문 찾기로 HWP의 `민원 문서`, HWPX의 `앞쪽`을 찾고 오른쪽 방향 키로 선택을 접어 문단 내부 캐럿을 만든 뒤 통과했다. 초기 거절 로그는 `consent-1664-{hwp,hwpx}.log`와 각 실행 폴더의 `local-proposal-status.png`다.

재현은 각 형식과 메뉴별로 새 폐기 Known Folder와 스크래치를 사용하는 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -ConsentMenu <ID> -ConsentDocument <합성 파일> -SourceRoot <고정 소스> -InstallDirectory <게시 위치> -EditorSha256 <편집기 SHA-256> -ScratchDirectory <새 위치>`다. HWP에는 `-Hwp`, A002에는 위 검색어를 `-ConsentSelection`으로, A007에는 `-ConsentCellPoint 133,169`를 추가한다. 로그와 고정 소스는 `build/task17/a2accde5/` 아래에 있다.

검수용 시료는 `build/task17/a2accde5/fixtures/`에 복사했다. 초안과 문단 삽입에는 이전 합성 본문 `body.{hwp,hwpx}`를, 표에는 A005에서 독립 검수한 엔진 API 표 `table.{hwp,hwpx}`를 쓴다.

| 시료 | SHA-256 |
| --- | --- |
| `body.hwp` | `b749862bbb2f58f307e23126cc7fdeed838342c316e0731d4afc7f1aadaf4d5d` |
| `body.hwpx` | `b804bf146ed4bcc89df5ce8b2bd4af54e8345f6f77b8366a92f3f1399aea3bc1` |
| `table.hwp` | `a72424b24ea53f5ee98d9ac526d36eb00508d408d0aed434227b4884ecb6a691` |
| `table.hwpx` | `82639e6f2e8f3a342b7c8d4abfb2ee02aeb9a27a56a10feffd547d00b0f50e0a` |

실제 공급자 연결·전송, 키 저장, 계정 변경, 응답 이후 초안·문단·표 적용은 미실행이다. 검사자가 별도 빌드를 시작하거나 이전 키트를 실행하지 않았다. 공용 main·진행 문서·원격 변경은 없었다.
