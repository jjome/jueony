# NR-25/26 f2e8e6d9 A005 설치본 셀 주소와 요청 전 거절

제품 `f2e8e6d9dbdd81259ceb7ce333f8d41419aa8f0a`, 엔진 `2d33cc40da36477e` 256패치. 기존 오프라인 설치본과 GUI SHA-256 `62b97158c3e427ee0abf5b8686f1fc935f435635ba31b7b6e000e6dbc9a3c1cd`을 재사용했다. [설치 출처와 지문](nr-25-f2e8e6d9-installed-ai-consent-and-pdf.md)

## 엔진 API 시료 재검수

작업 02의 통과 하니스가 엔진 API로 생성한 `build/rhwp-wrap/g098/a005-exact-seed.{hwp,hwpx}`를 별도 검수 위치로 복사했다. 이전 XML 입력은 작업 02의 기하 진단에서 후속 본문이 표 경계를 3.77 DIP 침범했다. 아래의 설치본 통과는 엔진 API 시료에 해당하며 이전 보호 거절은 유지한다.

설치본 매니페스트, 엔진 출처, 실행 파일 3종을 기존 영수증과 다시 대조했다. 설치 CLI `inspect`와 `audit`는 두 형식에서 1쪽·표 1개·비병합 셀 4개 및 감사 이슈 0개를 보고했다. 설치 CLI `export-pdf`와 기존 절대 경로 Poppler `pdftotext -bbox`로 AA·BB의 렌더 위치와 표 아래에 놓인 후속 본문을 확인했다. 별도 폐기 프로필의 F5 화면에서 두 형식의 `133,169` DIP는 AA(0,0), `292,249` DIP는 BB(1,1)로 확인했다. 두 창 모두 1034×761px, 96 DPI, 쪽 맞춤 58%였다.

새 폐기 프로필에서 F5를 사용하지 않고 AA 클릭 → 실제 `병합 시작 셀 지정`(1060) → BB 클릭 → 실제 AI 메뉴 `1656`을 실행했다. 두 형식에서 갱신된 일반 병합 메뉴가 활성화됐으며, 합성 임시 키로 외부 전송 동의 창을 열어 목적지와 로컬 절대 경로 미노출을 확인한 뒤 취소했다. 두 편집기는 종료 코드 0으로 닫혔다. 응답 창과 키 저장 창 및 자격증명 디렉터리가 나타나지 않았고 원본·작업 사본·합성 업무 상태 해시가 유지됐다. 실제 요청 전송과 응답·편집 적용은 미실행이다.

재현은 아래 기존 명령에 `-ConsentDocument <a005-exact-seed 파일> -ConsentCellPoint 133,169 -ConsentRectangleEndPoint 292,249`를 사용한다. 각 형식은 독립 폐기 프로필에서 실행한다. 다음 경로는 `build/task17/f2e8e6d9/` 기준이다.

| 산출물 | SHA-256 |
| --- | --- |
| `a005-exact-seed.hwp` 및 동의 검사 작업 사본 | `a72424b24ea53f5ee98d9ac526d36eb00508d408d0aed434227b4884ecb6a691` |
| `a005-exact-seed.hwpx` 및 동의 검사 작업 사본 | `82639e6f2e8f3a342b7c8d4abfb2ee02aeb9a27a56a10feffd547d00b0f50e0a` |
| `a005-exact-geometric-cli.log` | `60d6e625dba7b0c5101f38eb65ac177c76431ac68ae7a4eaa6247458f560a91b` |
| `a005-exact-cells-hwp.log` | `4b117643d5aeb554f6d8bb0141adf85f32508b4dca1b95e2b2dc7e24a80ef66c` |
| `a005-exact-cells-hwpx.log` | `b78531fb25a1b4d66eeb6c503313f65a550e79e030996db7337dc475c87c02a3` |
| `a005-exact-consent-{hwp,hwpx}.log` (각각) | `ad28d77bc0030ece6520f3e12331694b30178a37d918b74f9e13a7d744a2eb83` |

F5 화면은 `a005-exact-cells-{hwp,hwpx}/rectangle-{start,end}-f5.png`에 있다.

## 이전 XML 비교 시료와 좌표

기존 `a048-exact-split.hwpx`의 독립 검사 사본에서 `Contents/section0.xml`의 첫 본문 표만 조정했다. 표 크기는 24,000×10,000 HWPUNIT, 셀은 행 우선 AA·AB·BA·BB 각각 12,000×5,000 HWPUNIT이며 다음 본문은 `후속 본문`이다. 셀 줄 폭은 10,980 HWPUNIT이다. 원본 Rust 시험과 같은 표 크기, 셀 문자열, 다음 문단을 사용했고, XML에서 생성한 독립 입력이므로 엔진 API로 생성한 시험 파일과 바이트 동일성은 주장하지 않는다. HWP는 설치 CLI로 변환했다.

두 파일을 설치 CLI의 `inspect <파일> 1`, `audit <파일> 1`로 검사했다. A4 한 쪽(793.7067×1122.48 DIP)에 표 하나와 비병합 셀 넷, 감사 이슈 0개를 출력했다. `export-pdf`와 고정 Poppler `pdftotext -bbox`에서 AA·AB·BA·BB의 렌더 위치가 두 형식에서 같았다. AA의 PDF 텍스트 시작은 (92.97, 121.946)pt, BB는 (212.97, 171.946)pt다.

- HWND 클라이언트는 두 형식 모두 1034×761px, 96 DPI였다. 클라이언트 화면 원점은 HWP `60,103`, HWPX `34,77`이었다. 캡처는 두 형식 모두 쪽 맞춤 58%를 표시했다. 28px 탭, 30px 상태줄, 위아래 24px 여백을 적용한 쪽 원점은 클라이언트 기준 약 `285,52`였다.
- 시작 `133,169`와 끝 `292,236` 페이지 DIP는 클라이언트의 약 `363,151`, `456,190`에 해당했다. 별도 검수 창에서 같은 클릭 직후 F5 블록을 캡처했다. 두 형식 모두 AA(0,0)와 BB(1,1)가 각각 하이라이트됐다. 동의 검사에서는 셀 모드를 전환하지 않고 같은 위치를 클릭했다.

## 정규 메뉴의 실제 종결점

두 형식에서 AA 클릭 뒤 `병합 시작 셀 지정`(1060)을 실행했다. 상태줄에 같은 표의 끝 셀을 선택하라는 안내가 나타났다. BB 클릭 뒤 Edit 메뉴를 새로 갱신해 일반 `셀 병합`(1061)의 활성 상태를 확인했다. 실제 AI 메뉴 `OpenAI 사각 셀 병합 제안…`(1656)을 실행하면 두 형식 모두 “이 본문 위치는 제안한 편집을 지원하지 않습니다.”가 표시됐다. `OpenAI 요청` 창이 나타나기 전 거절이며 앞선 검수의 문맥 불일치보다 뒤 단계다. 고정 소스에서 이 분기는 `capture_agent_rectangle_merge`의 사전 검사 `checked_page`가 반환하는 `ProtectedRange`에 해당한다. 개별 하위 조건은 설치본에서 노출되지 않았다. 다음 본문 앞에 빈 문단을 하나 추가한 대조군도 요청 창에 도달하지 않았다. HWP 대조군은 갱신된 일반 병합 메뉴도 비활성이어서 같은 단계의 결과로 세지 않았다.

XML 비교 시료는 두 형식 모두 동의 창에 도달하지 않았다. 창이 나타나지 않은 뒤 두 편집기는 각각 정상 종료 코드 0으로 닫혔다. 원본·작업 사본·합성 업무 상태 SHA-256을 확인했다. 운영 요청·계정·키, 앱 빌드 및 공용 main·진행 문서·원격 변경은 없었다.

## 재현과 산출물

앞선 [설치 검사 명령](nr-25-f2e8e6d9-installed-ai-consent-and-pdf.md#ai-정규-메뉴)의 `-ConsentMenu 1656 -ConsentCellPoint 133,169 -ConsentRectangleEndPoint 292,236`에 해당 입력을 지정한다. 먼저 `-ConfirmRectangleCells`로 F5 캡처를 만들고, 새 폐기 프로필 및 스크래치에서 이 스위치 없이 실제 메뉴를 실행한다. 아래 파일은 모두 `build/task17/f2e8e6d9/` 아래에 있다.

| 파일 | SHA-256 |
| --- | --- |
| `a005-wire-shape.hwp` | `f5bdf1dc281509c7ee7610f857c0523872b309acd32bbda9fc98666843ee9f4d` |
| `a005-wire-shape.hwpx` | `00244629e094ef051388dea5fea0c53d5d144c269a3dfe3a5d63a443a034eb65` |
| `a005-geometry-hwp.log` | `29da6a856b0ed50601e7275f87495ee0f6e4bd93bcd9613336aa81ebe60d607d` |
| `a005-geometry-hwpx.log` | `15647c035b25fd3d48d4f38d30b8c72a23cddc6efd3f2eef1ac9d60ad2c29e40` |
| `a005-diagnostic-{hwp,hwpx}.log` (각각) | `a0dba0e545218eedc929b31008a1149558d3c7884f6dc5cce62b8f2c874dc605` |
| `a005-diagnostic-hwp/local-proposal-status.png` | `60fb3e8a63e2f03fb44adcde50b3a9131f832174e0a50cb192e139f274b5b48d` |
| `a005-diagnostic-hwpx/local-proposal-status.png` | `42b414172357359d755f47bad60e813d7a8de0cbbab38dfac0a6e8a4ec6bf663` |

셀 주소 화면은 `a005-geometry-{hwp,hwpx}/rectangle-{start,end}-f5.png`에 있고, 시작 지정 및 끝 셀 직후의 화면은 `a005-diagnostic-{hwp,hwpx}/rectangle-{mark-start,end-before-ai}.png`에 있다.
