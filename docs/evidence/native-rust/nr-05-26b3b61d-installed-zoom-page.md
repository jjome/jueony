# NR-05 정규 설치본 배율 왕복과 표시 쪽

로컬 main 점검 기준은 `bca1a926cc506a92e44427b6ee3eb66603ab7d2d`였다. 실제 GUI는 기존 정규 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치다. 기존 공식 키트와 게시 위치에서 실행 파일 3개·엔진 출처·패키지 매니페스트 SHA-256을 다시 대조했다. 매니페스트는 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`, GUI는 `d44455ac601c85703b39251dd6f2cbd2eb4f56c53576d45490877ecb44e0e2d2`였다. [전체 지문과 출처](nr-25-26b3b61d-installed-section-consent.md)

G125 합성 HWPX 사본의 두 표 셀 문자 `한`을 쪽별 `앞`·`뒤`로 바꿨고, 설치 CLI로 HWP를 생성했다. `inspect <파일> 1-2`는 두 형식 모두 A4 두 쪽, 각 쪽에 표 1개를 보고했다. 형식마다 별도 폐기 프로필을 사용했다.

첫 화면의 Win32 현재 쪽 접근성 텍스트는 `앞`이었다. 실제 보기 메뉴 **다음 쪽**으로 이동한 뒤 **실제 크기 → 쪽 맞춤 → 실제 크기**를 실행했다. 두 형식의 여섯 캡처 모두 상태줄은 `2 / 2쪽`이었고, 현재 쪽 접근성 텍스트도 매 단계 `뒤`였다. 캡처의 y=105 행에서 흰 용지 내부 폭을 비교하면 두 형식 모두 792 → 462 → 792px이었다. 실제 크기 100%에서 쪽 맞춤 약 58%로 변했다가 복귀한 것을 확인했으며, 상태줄 문구 영역은 각 형식 내 세 캡처에서 픽셀이 같았다. 편집기는 모두 종료 코드 0으로 닫혔다.

| 시료·로그 | SHA-256 |
| --- | --- |
| `two-page-zoom.hwp` 원본과 작업 사본 | `59c0f4a0ede04c5433dd74d5107e4f071b84aaffa6871688e6b16b360b674a31` |
| `two-page-zoom.hwpx` 원본과 작업 사본 | `0d0dd17d34a55c5182de8346a37e5ce32c0192e77c30c146fc4f3303970a892c` |
| `zoom-hwp.log` | `cb944df94bf2bec39d99e998f848a1aa1c0c73cb9b90da8676fae10bcd6b0d65` |
| `zoom-hwpx.log` | `eac5a528ede0d5df8693616a8932fbe466dffccf60f02375040e65bf39d0619a` |
| `zoom-pixels.log` | `ee9b1cbb1949e6be28de6f7a2e763177106bc787ef063100071cd25f54df9397` |

재현은 `Verify-NativeInstalledZoomPage.ps1 -SourceRoot <고정 소스> -InstallDirectory <기존 게시 위치> -EditorSha256 <위 GUI 지문> -Document <두 쪽 시료> -ScratchDirectory <새 위치>`로 실행한다. 로그·시료 및 각 형식의 `01-actual.png`, `02-fit.png`, `03-actual.png`는 `build/task17/26b3b61d/nr05-zoom/` 아래에 있다.

조판 좌표·회전·재시작 저장은 미실행이다. 사용자 설정·Windows 정책·전역 입력·새 빌드·제품 코드·공용 main·진행 문서·원격 변경은 없었다.
