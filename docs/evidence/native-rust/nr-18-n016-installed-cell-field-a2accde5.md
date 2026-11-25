# N016 깊이 1 누름틀 읽기 창 설치 검수

기준 `a2accde5382a138d81f41c4307088345d85df561`, 엔진 `2d33cc40da36477e` 및 패치 256개. 지정 `package-a2accde5/offline-kit`의 매니페스트 `7d2f0e5cc6a2d8d0025a79f9e06119efc00c5be5d41adf9d686180cf9de8843e`를 대조하고, 정규 설치 스크립트로 폐기 경로에 설치했다.

기존 `nested-cell-search.hwpx`의 루트 표와 N016 테스트의 ClickHere XML을 재사용했다. 인접 열 0·1의 제어 ID는 각각 10·11이고, 두 값은 `가😀나`다. 처음 만든 XML 시드는 HWPX 설치 창에서 표를 표시하지 않았다. 동일 키트 CLI로 HWP 및 정규화 HWPX를 만든 뒤 두 형식 모두 표 위치를 확인하고 검사를 진행했다.

실제 편집기 클라이언트 좌표 `(371,136)`과 `(482,136)`을 각각 클릭하고 기존 `캐럿 위치의 누름틀 편집` 메뉴를 호출했다. 두 클릭 각각 별도 `표 셀 누름틀 값 보기` HWND를 열었다. 창 소유자가 편집기 HWND임을 확인했고, 편집 컨트롤 610의 `ES_READONLY`와 값 `가😀나`를 대조했다. 취소 후 문서는 같은 형식으로 새 이름 저장했고, 새 편집기에서 사본을 열었다. 원본 바이트와 사본 재열기 전후 SHA-256이 유지됐다. 사본의 필드 시작·끝 참조, 두 열과 서로 다른 ID를 대조했다. 읽기 창에는 ID가 표시되지 않으므로 소유자 구분은 정확한 클릭 위치와 저장 구조로 입증한다. 네 편집기 프로세스 모두 정규 종료 코드 0이었다.

| 형식 | 편집기 HWND | 읽기 창 HWND | 입력 SHA-256 | 사본 SHA-256 |
| --- | --- | --- | --- | --- |
| HWPX | `0x6B904FC` | `0x40101DE`, `0x40201DE` | `8730fdf3d1064175ca9f3053933e17df047395f85608ddfa8474008f50703a57` | `6cd2a5cf4266f41898bb3d5155d525f502260a3dc311f1743f895a085210c8e8` |
| HWP | `0x7EB04B8` | `0x589023C`, `0x58A023C` | `bd01313bb860edbc02a2184d8967dcc407a19fdb9d03cd6f66ea2602c639dca2` | `178a969ef2d086a4ebb479d231faf0af58f00fbc2170798621101b9239e24960` |

```powershell
& ./scripts/native-verification/Test-InstalledN016CellField.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch -Points 371,136,482,136
```

다른 창 크기에서는 새 폐기 경로에서 `-CapturePointerLayout`으로 좌표를 다시 확인한다. 결과는 `build/n016-installed/canonical/result.json`에 있다. 재시작 선택 저장, 새 빌드, 운영 프로필 및 외부 서비스는 사용하지 않았다.
