# NR-02 G003 Windows 독립 최소 검수

기준 `86798a66e981a9f527b99ab66ff2c1918e5ed69a`.

검수기는 기존 `editor-app-tests.exe`의 세 테스트를 개별 자식 프로세스로 실행한다. `Build-NativeCheckpointProbe.ps1 -IsolatedDesktopTests` 또는 잠금 엔진과 의존성을 사용하는 `cargo test --no-run --locked --offline --bin jueony-editor-native --features native-isolated-desktop-tests`로 독립 테스트 실행 파일을 준비한다. Cargo로 빌드한 경우 테스트 EXE를 `editor-app-tests.exe`로 복사한다.

실행 명령은 `./scripts/Verify-NativeWindowsMinimum.ps1 -Probe $probe -OutputDirectory $newOutput -MingwBinDirectory $mingwBin`이다.

| 검사 | 입력과 확인 범위 |
| --- | --- |
| 문서 | 임시 HWP·HWPX에 한글·보충 평면 문자를 넣고 실제 창의 쪽 나눔, TSF 캐럿, 실행 취소·다시 실행과 새 사본의 재열기를 검사한다. |
| 포커스 | 합성 중첩 표를 HWP·HWPX로 열어 실제 창 클릭, 키 이동, 포커스, F5 선택 범위 복원과 원본 바이트를 검사한다. |
| 렌더 | 합성 한영 본문과 PNG를 실제 HWND Direct2D 대상으로 그린다. 손실을 주입하고 대상을 재생성해 같은 문서를 다시 그리는지 검사한다. 144 DPI는 테스트 설정이다. |

각 자식은 별도 작업 폴더와 임시 경로, 테스트가 명시한 격리 프로필을 사용한다. 설치 앱 시작 경로와 실제 사용자 프로필·키는 작업 범위 밖이다. 새 출력 폴더에 케이스별 표준 출력·오류와 `result.json`을 남긴다. 결과 JSON에는 실행 파일 해시, 종료 코드, 시간 초과 및 통과 상태가 들어간다. 세 자식이 각각 한 건을 통과하면 전체 종료 코드는 0이다. 격리 데스크톱 생성 권한이 필요하다. 실제 모니터 배율 변경, 물리 장치 손실 및 프린터는 별도 검증 대상이다.
