# 설치본 1661·1662 전송 동의 취소 준비

기준은 `a2accde5382a138d81f41c4307088345d85df561`이다. 메뉴 1661은 `OpenAI 제목행 반복 변경 제안…`, 1662는 `OpenAI 문단 번호 모양 복제 제안…`이다. 기존 02·10의 양형식 시험에서 사용한 문서 구성과 입력을 재사용했다. 실제 기관 문서나 운영 프로필을 사용하지 않았다.

| 대상 | 필요한 시작 상태 |
| --- | --- |
| 1661 HWP·HWPX | 35개 선행 본문과 12×2 직속 표가 있는 합성 시료. 페이지 나눔은 행 단위, 제목행은 첫 행 하나, 반복은 꺼짐. 1쪽 첫 제목행의 첫 셀 내부에 캐럿을 둔다. |
| 1662 HWP·HWPX | 첫 일반 본문 문단을 대상으로 선택하고 둘째 문단에 있는 원본 번호 정의를 쓴다. `AI 문단 번호 모양 복제` 입력값은 생성기 기준 `2:1`이다. |

생성기 소스는 이 문서 옆에 있다. 공식 256패치의 기존 Windows GNU 하니스 라이브러리를 링크한 작은 생성기만 사용했다. 실행 명령은 `build/rhwp-wrap/nr23-installed-consent-a2accde5/seed.ps1`에 있고 시료는 같은 디렉터리의 `fixtures`에 있다.

| 파일 | SHA-256 |
| --- | --- |
| 1661.hwp | `6a11cffbd34e295aeaf1ffb24dc412f244b007a223e5b37f14b9836350d5acff` |
| 1661.hwpx | `91eeb0616d8bb2af23ea4e6765f4118d15b208e1188c983d1ceb128bd1e3de0f` |
| 1662.hwp | `d763325213ddec91ac4e6e7dca53e9ef77f52d2e0cf6f14014ddb37b00ecaa19` |
| 1662.hwpx | `0b2d168dfdda5c4a4ac256734bf1591938a169e8e7c810a0a946050c971ebf01` |

최종 확인 시의 `package-a2accde5`에는 빌드 로그가 갱신되고 있었으며 `offline-kit/package/package.json`이 없었다. 제품 매니페스트와 GUI·CLI 해시 대조, 설치본의 실제 메뉴, 동의 창 취소 및 정규 종료는 미실행이다. 이전 `35d8c0c0` 설치본은 이 검증에 사용하지 않았다.

다음 실행은 키트 매니페스트와 앱·CLI 해시 일치 여부를 먼저 확인한다. 제품의 AI 편집 경로는 `gpt-4.1-mini` 모델 선택이 저장 또는 세션에 이미 있어야 요청 창을 연다. 요청 창은 저장된 키가 없으면 빈 키 입력을 승인하지 않는다. 기존 성공 시험은 메모리의 합성 설정으로 이 조건을 채웠다. 키 변경 금지 조건에 따라 이번에는 키를 입력하거나 저장하지 않았다. 이미 조건을 만족하는 폐기 프로필이 제공되기 전에는 전송 동의 창의 독립 취소 검증을 시작할 수 없다. 조건을 만족하면 명령별로 독립 실행해 `OpenAI 외부 전송 확인`만 취소하고 원본 및 작업 사본 해시와 정상 종료를 대조한다.

## 완성된 키트의 정규 Win32 검수

같은 기준의 완성된 키트를 전용 작업트리에 설치했다. 매니페스트 SHA-256은 `7d2f0e5cc6a2d8d0025a79f9e06119efc00c5be5d41adf9d686180cf9de8843e`, GUI는 `d6072e4cc1be0478dba7b89b29c9b239ec6dec2deba937665462d73279b452bb`, CLI는 `5cf705a8fa2ff1c462cf93df0926b6848f2f2c051e5a8d8687b4aa5e942a6fe6`다. 설치 스크립트와 검수 스크립트에서 대조했다. 생성기의 1661 첫 제목 셀 중심 좌표는 양형식에서 (257.0067, 908.8133) DIP였으며 시료 해시는 위 표와 같았다.

빈 폐기 프로필에 `gpt-4.1-mini` 모델 선택만 넣었다. 17번 하니스의 합성 입력 문자열을 요청 창에 일시적으로 넣었고 실제 키를 읽거나 바꾸지 않았다. 정규 GUI로 네 번 독립 실행했다. 1661·1662 각각 HWP·HWPX에서 실제 메뉴 ID, 소유된 요청·전송 확인 창, 고정 프롬프트를 확인한 뒤 전송 확인에서 취소했다. 네 프로세스 모두 정상 종료했고 원본·작업 사본·업무 스냅샷의 해시가 유지됐다. 자격 증명 디렉터리가 생성되지 않았다. 외부 전송과 편집 적용은 실행하지 않았다.

~~~powershell
$root = (Get-Location).Path
$out = "$root/build/rhwp-wrap/nr23-installed-consent-a2accde5"
$run = Join-Path ([IO.Path]::GetTempPath()) ('nr23-consent-' + [guid]::NewGuid())
& "$root/docs/evidence/native-rust/nr-23-installed-1661-1662-consent.ps1" `
  -SourceRoot $root -InstallDirectory "$out/install/Jueony-0.1.0-win-x64" `
  -FixtureDirectory "$out/fixtures-verified" -ScratchDirectory $run
~~~

기존 설치본 검수 도구로 실행해 종료 코드 0이었다. 새 패키지나 전체 빌드는 실행하지 않았다.
