# NR-23 Win32 셀 치환 기록 후보

기준 커밋은 81d2abc5다. 이전 NR-23 커밋 다섯 개를 후보 worktree에 적용한 후 UI 연결을 별도 커밋으로 기록한다.

직접 편집할 수 있는 표 셀에 커서를 놓고 업무의 저장된 반복 치환 목록에서 정의를 선택한다. 셀 치환 기록을 누르면 기존 변수 입력 창이 열린다. 찾을 문구는 셀 문단 전체와 일치해야 한다. 승인 창은 셀의 변경 전후 텍스트를 표시한다. 승인 취소 시 문서 편집과 기록 저장을 건너뛴다. 승인 후 활성 업무와 셀을 다시 확인하고 한 편집으로 변경한 뒤 선택한 정의 이름으로 업무 기록을 저장한다. 이름 충돌이나 저장 오류가 발생하면 편집이 적용됐고 기록 저장은 실패했다고 알린다. 본문 실행은 기존 경로를 사용한다.

공유 영역의 변경점은 매크로 목록 버튼과 선택 분기, 공용 승인 창의 셀용 진입점, Window 업무 분기, Preview의 셀 승인 및 캐럿 갱신이다. 엔진, 메뉴 ID, 저장 스키마는 선행 커밋의 계약을 사용한다. 기록 사본을 다시 여는 범위는 라이브러리 포트에 있다.

## 표적 검사

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native nr23_win32
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --lib nr23_
```

편집기 테스트는 합성 HWP·HWPX에서 변수 해석, 검토 폐기, 승인 한 번과 Undo 한 번, 원본 인코딩 보존을 확인한다. 라이브러리 테스트는 실제 양식 파일 바이트 보존, 저장 사본 재열기, 다른 셀 기하의 거절을 확인한다. 검증은 Win32 바이너리의 편집기 포트와 라이브러리 포트에서 실행하며 대화형 데스크톱 입력 확인은 별도다.

현재 래퍼와 두 테스트 바이너리를 Windows GNU 캐시로 빌드했다. `window-tests.exe nr23_win32` 1개, `library-tests.exe nr23_` 5개가 통과했다. 로그는 `build/rhwp-wrap/nr23-win32/verified.log`에 있다.

## 64033d63 호환 검증

공용 Window의 승인 import 충돌 한 곳을 해결했다. 현 main에서 이동한 Agent 승인 경로를 유지하고 셀 승인 함수만 가져왔다. 기존 모달 테스트 패턴을 사용해 실제 Win32 목록, 변수 입력, 검토 창을 타이머로 구동했다. 대화 상자와 편집기 포트를 같은 테스트에서 호출한다.

`modal-tests.exe nr23_win32`에서 합성 HWP와 HWPX 두 형식을 실행했다. 승인 취소 후 편집 이력이 비어 있고 승인 후 리비전이 한 번 올라간다. 저장한 기록을 다시 열고, 결과 파일을 다른 편집기에서 읽은 뒤 한 번의 Undo로 원래 셀을 복원한다. 소비자 원본 파일 바이트를 비교한다. 선행 스키마 및 잘못된 기하 거절은 `latest-library-tests.exe nr23_`의 라이브러리 표적이다. 실행 로그는 `build/rhwp-wrap/nr23-win32/modal-64033d63.log`에 있다.
