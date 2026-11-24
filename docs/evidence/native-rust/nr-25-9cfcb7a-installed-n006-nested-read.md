# NR-25/26 9cfcb7a 정규 설치 N006 양형식 읽기

작업 17 · 2026-11-25 · Windows x64

제품 `9cfcb7a27865c0f25809861bf65ba50786529190`, 엔진 `14adbbf83c779371`(255패치)로 N006 한 가지를 검수했다. 앞서 설치한 N045 오프라인 키트의 패키지 사본에서 `package.json`, 엔진 매니페스트, 실행 파일 3종의 SHA-256을 다시 확인했다. 설치 실행 파일 3종도 같은 지문이었다. 원래 작업 01 산출물 경로에서 파일을 열 수 없어 지문이 같은 키트 사본을 사용했다. [패키지 및 설치 지문](nr-25-9cfcb7a-installed-round.md)

| 입력 | 정규 설치본 결과 | 사본 SHA-256 |
| --- | --- | --- |
| HWP 중첩 셀 | 소유 창의 동의에서 부모 셀·부모 문단·대상 셀·읽기 전용을 확인했다. 취소 시 결과창이 뜨지 않았으며 승인 시 `왼쪽`만 표시했다. | `04ca3467f1cedcfb342bddde58f395e2916e35a85115e1ef49d99c58d7ab8f9` |
| HWPX 중첩 셀 | 같은 취소·승인 및 정확한 `왼쪽` 표시. | `240c2ba4e72132574d9e1d10b81effd61ece3ce2f95f1be7423fd554e340c95f` |
| HWP 본문 | 정규 찾기로 `총사업비`를 선택했다. 취소 시 결과가 없었고 승인 결과가 해당 한글 단어와 일치했다. | `b749862bbb2f58f307e23126cc7fdeed838342c316e0731d4afc7f1aadaf4d5d` |
| HWPX 본문 | 같은 취소·승인 및 정확한 `총사업비` 표시. | `3c5fce9ac072d74e31573b3b6ee9a68b42144f1784a455b49c7bb7cff637777d` |

모두 실제 메뉴 `1700`으로 실행했다. 같은 확장자로 새 이름 저장하고 설치 CLI로 형식·쪽·표/셀 수를, 구조 확인 사본으로 본문·셀 텍스트 보존을 대조했다. 정규 창으로 재열기한 뒤 사본 해시는 유지됐고 각 편집기 프로세스는 종료 코드 `0`이었다. 합성 원본·작업 사본·업무 프로필 해시도 보존됐다.

중첩 입력은 고정 `g132-nested-span.hwpx`와 설치 CLI의 HWP 변환 사본을 사용했다. 원본 HWPX SHA-256은 `33f7bdbaefd672da157f61256b970c47d9358dfa42f54938cc2dfe5b2a12469b`, 변환 HWP는 `268ef0ce9a115cc21e2301cf46286148594c5bb30472e15b2dd9ec295749bc40`이다. 소스의 기존 격리 시험은 HWP 분기에서 동의 창이 없음을 기대한다. 그 기대를 정규판에 적용한 초기 시도에서 실제 동의 창이 관측됐다. 최종 실행은 이 설치 CLI가 생성한 HWP에 대해 취소·승인·표시를 실제로 검증했다. 차이의 원인 및 한컴 작성 HWP는 미검증이다.

## 재현

```powershell
$run = 'build/task17/9cfcb7a'
$receipt = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledPreviews.ps1 -Probe NestedRead -Hwp:$hwp `
  -SourceRoot "$run/source" -InstallDirectory $receipt.install `
  -EditorSha256 $receipt.sha256.'jueony-editor-native.exe' `
  -DocumentCliSha256 $receipt.sha256.'jueony-doc.exe' -ScratchDirectory $scratch
```

두 형식에 각각 빈 폐기 프로필과 새 출력 경로를 지정한다. 종료 코드 `0`인 로그 두 개를 `build/task17/9cfcb7a/`에 보존했다. `n006-hwpx-final.log` SHA-256 `a317818347f02eecfc02e963b26190f27a9f11f452970b4dcdb56833168e62fd`, `n006-hwp-approve.log` SHA-256 `6f083453b69577a02f7c4c5a9c01e51efc763772efb8a50e465817581b3e7835`. 물리 입력·IME, 한글 2024, 새 Rust 빌드, 운영 서비스는 `NOT_RUN`이다.
