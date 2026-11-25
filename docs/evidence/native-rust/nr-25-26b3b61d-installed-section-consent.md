# NR-25/26 26b3b61d 정규 설치 구역 제안 전송 동의 취소

제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치. 작업 01의 공식 키트 경로는 `build/rhwp-wrap/package-26b3b61d/offline-kit`다.

생산자 `source.log` 첫 줄의 제품 SHA와 `package-exit.log`의 종료 코드 0을 대조했다. 키트 영수증, `package.log` 및 설치 스크립트의 게시본 검증이 일치했다. 게시 위치는 `build/task17/26b3b61d/install-17/Jueony-0.1.0-win-x64`다.

| 키트 및 게시본 | SHA-256 |
| --- | --- |
| `package.json` | `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00` |
| `engine-source.json` | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |
| `jueony-editor-native.exe` | `d44455ac601c85703b39251dd6f2cbd2eb4f56c53576d45490877ecb44e0e2d2` |
| `jueony-doc.exe` | `f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b` |
| `jueony-workspace.exe` | `c581e04962550c1e81e4a8113e968770f9fa31af04fd5d2aa2ca0f51d0e36674` |

생산자 `source.log` SHA-256은 `e5a0bab972f6a6402568f59bce67a7fb9927da288d866467b7e969d1284331f7`, `package.log`는 `43ec599c49cbc0627f578be74cbf36d6dbc1abe02c8a325f421ef0b1d066a462`다.

| 메뉴 | 합성 입력과 실제 Windows 조작 |
| --- | --- |
| A028 `1666` 본문 구역 나누기 | 이전 합성 A4 5쪽 문서에서 `G127 PAGE`를 찾아 오른쪽 방향 키로 문단 내부 캐럿을 만든다. 별도 로컬 ‘구역 나누기 대상 확인’에서 원문과 소유자를 확인한 뒤 ‘예’를 선택한다. |
| A026 `1667` 이전 구역과 합치기 | 루프백 시험과 같은 고정 `section-merge-page-break.hwpx`를 사용한다. `오른쪽`을 찾아 선택을 접어 둘째 구역 본문에 캐럿을 놓는다. HWP는 새 설치 CLI로 생성한다. |

각 형식과 메뉴마다 새 폐기 Known Folder와 스크래치에서 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -ConsentMenu <1666|1667> -ConsentDocument <합성 파일> -ConsentSelection <검색어> -SourceRoot <고정 소스> -InstallDirectory <게시 위치> -EditorSha256 <편집기 SHA-256> -ScratchDirectory <새 위치>`를 실행한다. HWP에는 `-Hwp`를 추가한다. 외부 동의에서 목적지, 고정 지시, 합성 본문 검색어와 경로의 미노출을 확인하고 취소한다. 실행기는 탭 수, 합성 업무·원본·작업 사본 해시, 편집기 종료를 검사한다.

정규 HWP·HWPX 4건 모두 실제 메뉴 ID와 대화상자 소유자 확인 및 전송 동의 취소를 통과했다. A028에서 로컬 대상 창은 검색한 원문을 표시했으며, 외부 고지에서는 양쪽 모두 해당 검색어와 로컬 경로가 나타나지 않았다. 편집기와 검수 명령 종료 코드 0, 단일 열린 탭 유지, 원본·작업 사본·합성 업무 상태의 SHA-256 보존을 확인했다. 응답·키 저장 창이나 자격증명 디렉터리는 나타나지 않았다.

| 로컬 로그 또는 시료 | SHA-256 |
| --- | --- |
| `consent-1666-{hwp,hwpx}.log` (각각) | `7df75e68f1de25308a4323c374a876b0d8f00db0e6f7ce920b409ad8f37f5b72` |
| `consent-1667-{hwp,hwpx}.log` (각각) | `aae0086ddc7f5a4e860bd30058e953bc6620b2eb5b96d4a5f97168723e4feac5` |
| `fixtures/sparse-five.hwp` | `4f7987012f2e18dd6664855ba52ed256d62281a7b95c5ad27a7e6777094d8b06` |
| `fixtures/sparse-five.hwpx` | `929e3e512ace1ea07f8be08b8eec29f0a6862537e30b66e554f2397d009b537d` |
| `fixtures/section-merge-page-break.hwp` | `2bba032d1a4ca8bfd0754e249120cba0ac36738444460ff02ef4efb538aef3cb` |
| `fixtures/section-merge-page-break.hwpx` | `8154c547356aa797aad44366a40a9879890710a14df6959fdc9ec9485ee177df` |

위 산출물은 `build/task17/26b3b61d/`에 있다. A026의 HWP는 새 설치 CLI `convert`로 만들었고 `inspect`에서 두 형식 4쪽을 확인했다. 실제 공급자 접속·전송, 계정 변경, 키 저장과 편집 적용은 미실행이다. 별도 앱 빌드, 기존 키트 실행, 공용 main·진행 문서·원격 변경은 없었다.
