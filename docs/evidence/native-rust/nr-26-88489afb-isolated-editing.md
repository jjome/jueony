# NR-26 88489afb 격리 Windows 편집 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

앱 기준 `88489afb1a78fc7f03615d8a0849c0fbc7d998c0`을 Git 아카이브에서 확인했다. 아카이브 SHA-256은 `53319f542d0d114b907ce966f936cdf312cba1e400d030587b9345d201e2eaa2`다. 고정 래퍼와 앱 라이브러리, CLI, 앱 테스트를 기존 오프라인 캐시로 빌드했다.

테스트 소스 사본에만 비활성 데스크톱 연결과 검수용 변경을 적용했다. 구역 합치기 결과를 별도 파일로 다시 열고, 스타일 팝업을 HWP와 HWPX 각각에서 실행하며, 여러 문단 삭제 Undo·Redo 결과를 별도 사본에 저장한다. 손실 안내는 현재 테스트 창이 소유한 메시지 상자의 본문을 Win32 타이머가 읽는다. 각 사례는 종료 코드와 정확히 한 건의 실행 결과를 별도 자식 로그에 기록한다.

## 결과

별도 데스크톱과 프로필을 사용한 최종 자식 7개가 종료 코드 0으로 통과했다. `build/task17/88489afb/results-final/agent-children.json`에 자식별 로그 SHA-256과 결과가 있다. 결과 파일의 SHA-256은 `69fe3cfecf33768cd327968d0ad614d6592b271aa43ce7d848333b6e81cfd5cb`다.

| 검사 | 확인 내용 |
| --- | --- |
| 구역 합치기 | HWP·HWPX에서 메뉴 명령, 이전 쪽 나누기, 굵은 글자, 이모지 뒤 캐럿, 이웃 가로 구역, Undo·Redo, 사본 재열기 및 원본 바이트를 확인했다. |
| 문단 스타일 | HWP·HWPX 각각에서 실제 Win32 팝업 취소, 열린 동안 변경된 선택 거절, 적용, Undo·Redo를 확인했다. 두 저장 형식에서 직접 지정한 가운데 정렬과 이모지의 밑줄이 유지됐고 원본 바이트도 같았다. |
| 수식 채우기 | HWP·HWPX에서 F5 범위와 Win32 수식 창 취소·적용, `6.00` 계산, Undo·Redo, 저장 후 구조 및 원본 바이트를 확인했다. |
| 여러 문단 삭제 | HWP·HWPX의 정방향·역방향 Win32 드래그에서 UTF-16 선택 강조, 한 번의 Delete·Undo·Redo, 사본 재열기 및 원본 바이트를 확인했다. |
| 손실 안내 | 중첩 셀이 있는 HWPX를 HWP로 저장할 때 손실 안내의 전체 문구를 확인했다. 신규 대상 미생성, 기존 대상의 바이트 보존, HWPX 사본 재열기 및 원본 보존을 확인했다. |
| AI 회귀 | 채팅별 합성 모델·승인 회귀 자식이 통과했다. 정확한 소스의 모델 런타임은 29건 통과, 1건 무시, 0건 실패였다. `model-runtime.log`에 기록했다. |

정확한 앱 소스의 스타일 편집 회귀도 두 형식의 스타일과 직접 서식 저장·재열기에 통과했다. 로그는 `body-style-core.log`다. 첫 격리 UI 실행에서는 두 형식 모두 팝업 이벤트 타이머 단언에서 종료 코드 101을 반환했다. 검수용 소스 사본에서 비활성 데스크톱의 물리 커서 조회에 실패한 경우에만 합성 좌표를 사용했다. 실제 Win32 팝업에 타이머로 합성 메시지를 보내 재검사했다. 첫 실행의 증거는 `results-v3/agent-children.json`과 스타일 두 로그에 남겼다.

## 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`는 위 SHA를 검증한 아카이브를 푼 디렉터리다. [아카이브와 고정 도구 준비](nr-26-af6a8b3a-openai-pdf-checkpoint.md#재현)

```powershell
$root = 'build/task17/88489afb'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/editing-v4-source" -EditingCheckpoint
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/editing-v4-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/editing-v4" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/editing-v4/editor-app-tests.exe" `
  -OutputDirectory "$root/results-final" -EditingCheckpoint
& "$root/exact/editor-lib-tests.exe" model_runtime:: --test-threads=1
```

## 실환경 상태

설치된 한글 2024와의 상호 편집, 외부 실계정, 실제 두벌식 입력과 화면 읽기, 물리 장치와 실제 인쇄, 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
