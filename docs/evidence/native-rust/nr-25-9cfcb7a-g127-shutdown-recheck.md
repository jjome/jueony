# NR-25/26 G127 정규 설치본 종료 비교

작업 17 · 2026-11-25 · Windows x64

제품 `9cfcb7a27865c0f25809861bf65ba50786529190`, 엔진 `14adbbf83c779371`(255패치), 설치 GUI SHA-256 `ba673ef96cbafcfd4847187e7a62ac2bc58ce1e4edc7d6f0b2c302ddeaa8b304`를 사용했다. 앞선 검수에서 2·4쪽 PDF 저장 뒤 **창 닫기**로 주 창이 사라졌고, 해당 프로세스는 8초 내 종료했다는 확인을 얻지 못했다. 당시 로그와 PDF는 보존했다. [기존 설치 검수의 종료 관측](nr-25-9cfcb7a-installed-round.md)

각 실행에 별도 폐기 Known Folder와 동일 합성 HWPX 파일을 배정했다. 정확한 테스트 자식 PID와 주 창 HWND를 한 쌍으로 추적했다. 닫기 요청을 시작한 뒤 100ms 간격으로 창 존재와 프로세스 종료를 확인했다. PID 한정 `EVENT_OBJECT_DESTROY`를 받아 주 창 파괴를 별도로 관찰했다. 1초부터 CPU 누적량, 스레드 대기 상태, 남은 최상위 창을 기록하도록 했고, 45초가 지나면 해당 자식만 정리하도록 했다.

| 실행 | 닫기 경로 | 객체 파괴 이벤트 (ms) | 프로세스 종료 확인 (ms) | 코드 |
| --- | --- | ---: | ---: | ---: |
| 일반 열기·닫기 | `WM_CLOSE` | 29 | 146 | 0 |
| 미리보기 렌더 후 저장 없이 돌아오기 | `WM_CLOSE` | 28 | 139 | 0 |
| 2쪽 PDF 저장 | `WM_CLOSE` | 25 | 138 | 0 |
| 4쪽 PDF 저장 | `WM_CLOSE` | 22 | 136 | 0 |
| 2·4쪽 연속 저장 | `WM_CLOSE` | 16 | 133 | 0 |
| 2·4쪽 연속 저장 | 정규 **창 닫기** 메뉴 | 17 | 123 | 0 |
| 2·4쪽 연속 저장 재실행 | 정규 **창 닫기** 메뉴 | 17 | 142 | 0 |

새 실행은 모두 첫 1초 표본 전에 종료했다. 마지막 메뉴 실행은 종료 확인 시 해당 PID의 남은 최상위 창이 없음을 기록했다. 종료 뒤 남은 스레드는 관찰되지 않았고, 살아 있는 프로세스의 대기 표본을 채집할 조건은 발생하지 않았다. 2쪽 PDF의 SHA-256은 `1490607c529fc9c9e0c195155dbcfdf4dc4386202b6b8e61027854c855fcaf7a`, 4쪽 PDF는 `e360672a42707dbee3332d7d07b4734dbfed2236ae9b80b37fd77ee71a949de7`으로 이전 출력과 일치했다. 합성 원본과 사본의 해시는 모두 유지됐다.

고정 소스의 `apps/editor-native/src/window.rs`에서 `WM_CLOSE`(671행)와 메뉴의 `MenuCommand::Close`(822행)는 동일한 `FileCommand::Close`로 진입한다. 이 경로는 `DestroyWindow`(2359행)를 호출하며, `WM_DESTROY`(675행)는 `PostQuitMessage(0)`를 호출한다. 런타임에서 관측한 것은 명시적으로 보낸 `WM_CLOSE` 또는 메뉴 명령, 객체 파괴 접근성 이벤트와 실제 프로세스 종료다. 창 프로시저 내부 메시지를 계측한 기록은 없다.

같은 메뉴 경로를 포함한 추적 실행에서 이전 시간 초과는 재현되지 않았다. 이전 실행의 8초 이후 자연 종료 여부와 그때 Windows 부하가 원인이었는지는 확인할 수 없다. 별도 시스템 부하를 유발하는 시험은 `NOT_RUN`이다.

## 재현 및 로그

각 시나리오에 별도의 폐기 프로필과 새 스크래치 경로를 사용한다. `-ObserveSeconds 45`가 기본이다. `Both`는 두 배치를 같은 미리보기에서 연속 저장한다.

```powershell
$run = 'build/task17/9cfcb7a'
$receipt = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledPreviews.ps1 -Probe Pdf `
    -ShutdownScenario $scenario -CloseRoute $route -SourceRoot "$run/source" `
    -InstallDirectory $receipt.install -EditorSha256 $receipt.sha256.'jueony-editor-native.exe' `
    -ScratchDirectory $scratch
```

| `build/task17/9cfcb7a/` 로그 | SHA-256 |
| --- | --- |
| `shutdown-Normal.log` | `83a6e1fab0658e638adeb1abf793757a43a507793febc600a22000f4ece4ff85` |
| `shutdown-PreviewOnly.log` | `c1f3bdc7c21445101840fbab106a2bf29d3ba4f32656d2f745b8e46c504553ee` |
| `shutdown-TwoUp.log` | `c7d8e74d09835e90bfb53b9fd87e0da9a3b188d69cb94818cba57d715498b0a6` |
| `shutdown-FourUp.log` | `122a5e6c42a6119ec9a5178e24467300d332af7cc83258321e32286935ee2de7` |
| `shutdown-Both.log` | `a23018f5937e58cfda69f77f7b2d2f993a854ba8af6af2958b387c07db8ce474` |
| `shutdown-Both-menu.log` | `b3c42b94dab8dadbad40a3811e2773f2f74265703a16660202858046fa5e6c4` |
| `shutdown-Both-menu-repeat.log` | `6e3042aa30400eaf788dc69e667277a58190f44907302f676f7e1c04882c1eb9` |
