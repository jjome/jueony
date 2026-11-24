# NR-26 24905af8 문서 조판·개체 격리 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 앱 기준은 `24905af8c8f611cc623ca0250e62c382bcd3ec2c`다. Git 아카이브에서 커밋 ID를 확인했다. 아카이브 SHA-256은 `a0efb21dbc491ef074499c4c8c50d62417db44a9717ee9d6094354f896713b58`다. 고정 엔진 준비 소스와 검증된 오프라인 빌드 입력을 재사용했다.

사례별 자식은 별도 비활성 데스크톱에서 Win32 메뉴 명령, 마우스 메시지와 모달 타이머를 사용한다. 임시 디렉터리와 앱 데이터는 자식별로 분리한다. 테스트용 소스 사본에 2단 저장 사본 재열기와 상속 머리말·꼬리말 편집 및 Undo의 사본 재열기를 추가했다.

## 검수 범위

| 검사 | 양형식 단언 |
| --- | --- |
| 2단 | 메뉴에서 같은 폭의 두 단과 1200 HWPUNIT 간격 적용. 오른쪽 단의 실제 조판, 이웃 가로 구역, 캐럿, 중복 명령, Undo·Redo 및 저장 사본 재열기. |
| 문단 간격 | 문단 뒤 1200 HWPUNIT 적용. 다음 문단이 약 8 DIP 이동하고 직접 지정한 이모지 밑줄과 선택 유지. Undo·Redo와 저장값 재열기. |
| 상속 머리말·꼬리말 | 두 번째 쪽에서 첫 구역의 공유 선언을 취소·편집. 본문 포커스·캐럿, 다른 종류의 선언과 본문, 별도 편집·Undo 사본 재열기. |
| 표·그림 캡션 | 실제 선택과 모달 취소·적용, 표의 오래된 선택·탭 거절, 사본 재열기와 Undo. |
| PNG 크기·배치 | 그림 속성의 배치 전환과 크기 변경을 별도로 취소·승인. 이모지 뒤 앵커와 PNG 데이터 유지, 두 단계 Undo를 각각 바이트로 비교. |

각 검사에서 합성 입력 파일의 원래 바이트를 대조한다.

격리 자식 7개가 모두 종료 코드 0으로 통과했다. 표·그림 캡션과 PNG 속성의 Win32 데스크톱 핸들은 해당 자식이 종료될 때 Windows가 회수했다. 자식별 로그와 결과는 `build/task17/24905af8/results`에 있다. `agent-children.json`의 SHA-256은 `4438c2fcca04a21a1a6fd495f680d91aa99d2eeb1d50e17b4fabe8bc53ea2050`이다.

## 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`에 검증한 아카이브를 푼다. [아카이브와 고정 도구 준비](nr-26-af6a8b3a-openai-pdf-checkpoint.md#재현)

```powershell
$root = 'build/task17/24905af8'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/layout-source" -LayoutObjects
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/layout-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/layout-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/layout-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -LayoutObjects
```

## 별도 검수 상태

이전 `f34a0f3a` OpenAI 대용량 응답의 엄격 묶음 실행은 두 번 모두 `TimedOut`으로 실패했고, 같은 바이너리의 단독 실행은 통과했다. [이전 루프백 결과](nr-26-f34a0f3a-gemini-excel.md#openaiclaude-회귀)

한글 2024 설치·사용 환경은 답변 대기다. 한글 상호 편집, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시 검수는 `NOT_RUN`이다.
