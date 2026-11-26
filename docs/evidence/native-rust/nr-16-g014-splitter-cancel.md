# NR-16 G014 업무 대화상자 높이 조절

기준 `9b245e5b4b8cb2ccdb32becabb8f9b41f0090112`. G014 기능 문서와 [네이티브 업무 통합 계획](../../149-native-rust-work-plan.md)을 대조했다. 업무 관리 명령에서 여는 `show_workspace_dialog`의 채팅 목록과 연결 폴더 목록은 기존 우측 열에 함께 나타난다. 연결 루트와 펼친 직속 하위 폴더도 같은 목록에 있으므로 기존 `FOLDER_SPLITTER`를 사용한다. 분할 비율은 대화상자 수명 동안 유지되고 새로 열면 기본 비율이 적용된다.

구분선은 클릭 위치를 기준으로 이동한다. 제자리 클릭에 높이가 변하지 않으며 드래그 중 Escape, 취소 메시지 또는 캡처 손실에 직전 비율을 복원한다. 정상 버튼 해제는 변경을 적용한다. 좁은 창의 최소 경계에서 더 이동할 수 없는 입력은 기존 비율을 유지한다. 상하 방향키와 Home/End는 두 목록의 기존 최소 높이를 존중한다.

## 재현

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests::workspace_folder_split_preserves_native_lists_and_sources -- --exact
git diff --check
```

가벼운 표적은 실제 업무 창의 컨트롤 사양, 대화상자 템플릿, 입력 드라이버 및 제품 `workspace_folder_split.rs`를 기존 Windows GNU 의존성에 연결한다. `build/nr16-g014/repro.ps1`과 생성된 `probe.rs`에 진입점이 있다. 전체 편집기, 업무 저장소 및 설치판은 해당 표적에 포함하지 않는다. 가용 메모리 3GiB 이상이고 경쟁 링크가 없는 경우에만 링크한다.

정확 소스의 Windows GNU 표적 메타데이터 검사와 `git diff --check`가 통과했다. `build/nr16-g014/metadata.log` SHA-256 `eabb97b065cfe6cbefdcd19d6ee0548c8d27af12dcab1aef5a1037f59e44afec`. 첫 링크 확인에서 가용 메모리 2,219,500 KiB와 경쟁 프로세스 2개가 관측됐다.

실제 전용 데스크톱의 첫 표적은 드래그 이동 및 취소를 통과한 뒤 End 최소 높이에서 실패했다. 픽셀을 비율로 기록하고 다시 내림하는 과정의 오차를 확인해 끝점을 정확한 경계로 고정했다. 수정한 두 번째 실행은 최소 창 크기에서 위·아래 방향키와 Home/End 및 목록 스크롤 검사까지 통과했다. 그 뒤 제품과 다른 축소 대화상자에서 합성 DPI 전환을 보내자 목록 높이 판정이 실패했다. 따라서 가벼운 입력 표적은 현 DPI에서만 평가하며 실제 업무 창의 전체 DPI 테스트는 미검증으로 둔다.

| 로그 | SHA-256 |
| --- | --- |
| `build/nr16-g014/first-stderr.log` | `f1b472560b589e2b6a98cceedcfde2e23d9c34aa43924966616243dec6194904` |
| `build/nr16-g014/dpi-stub-stderr.log` | `55d4558e826a7646c73a420c9183550bb4b6efd2532d459576fcd0b1444fa571` |

DPI를 제외한 표적의 타입 검사는 통과했다. 마지막 2분 링크 대기 내 모든 표본에서 경쟁 컴파일이 관측되어 이 재실행의 독립 종료 코드는 확보하지 못했다. 링크 부하 로그는 build/nr16-g014/link-preflight.log에 있다. SHA-256은 4a0556850513580cb1b1e6fd5eb3847f5aaa36be579599c6c0c62bd9a4f74aaa다.

## DPI 경계 후속 검수

N023의 b19a59daf 검증은 합성 메시지와 실제 HWND DPI 조회를 구분하고 HWND 한정 테스트 값을 따로 대입했다. G014의 이전 실패는 현재 HWND DPI를 다시 넣어 메시지만 보낸 축소 창에서 관측됐다. 그 실행은 실제 DPI·프레임을 전후 기록하지 않았으므로 DPI 값 불변이 목록 높이 실패의 직접 원인인지는 확정할 수 없다.

정규 회귀에서는 가짜 DPI 전환을 제거하고 같은 HWND를 기본 크기에서 최소 크기로 실제 축소한 뒤 원래 프레임으로 되돌린다. 복원된 상하 목록 높이, 선택, 스크롤, 구분선 포커스와 동일 OS DPI를 확인한다. 제품 DPI 처리나 공용 조판은 수정하지 않았다.

기존 실제 업무 창의 컨트롤·템플릿을 사용하는 검수본에서 새 축소·복원 입력 구간은 Windows GNU 타입 검사를 통과했다. 생성 소스 `build/nr16-g014/restored-size/probe.rs` SHA-256 `b09080b74300ede7a4fd97239e360b8ec4f3dfc796ac61a0633b8dfe4d784191`. 별도 비교 하니스 `build/nr16-g014/dpi-followup.ps1`는 실제 DPI·클라이언트·프레임·목록 높이를 합성 메시지 전후와 프레임 수동 복원 후에 기록하도록 준비했다. 3GiB와 낮은 경합 조건이 동시에 충족되지 않아 두 후속 하니스의 실행 및 종료 0은 확보하지 못했다. 경쟁과 메모리 표본은 `build/nr16-g014/followup/link-preflight.log`에 있다.

## d52dfc718 격리 Win32 재실행

가용 4,346,636 KiB, 경쟁 링크 0개, CPU 45%에서 기존 Windows GNU 캐시로 소형 표적을 한 번 링크했다. 제품 스플리터, 업무 대화상자 컨트롤과 템플릿, 실제 창 크기 복원 테스트를 사용하고 양 목록에는 합성 행을 넣었다. 정상 모드는 종료 0이었다. 기본·최소·원래 크기의 실제 HWND에서 드래그 시작 위치, Escape, 캡처 손실, 버튼 해제, 방향키, Home/End, 목록 높이·선택·스크롤과 포커스를 확인했다. 전체 앱 링크와 실사용 프로필은 사용하지 않았다.

같은 EXE의 별도 PID에서 정상 검사를 끝낸 뒤 현재 DPI를 담은 합성 메시지를 보냈다. 실제 DPI는 96, 클라이언트는 686×454, 프레임은 702×493으로 유지됐다. 목록 높이는 메시지 전 49/80px, 직후 0/0px, 재배치 후 0/454px였다. 실제 DPI나 창 크기 전환 없이 메시지만 보내도 축소 하니스에서 높이 실패가 재현됐다. 이는 합성 메시지 경로의 증거이며 실제 모니터 전환이나 전체 제품 DPI 동작은 미검증이다.

| `build/nr16-g014/execute-d52dfc718` 산출물 | SHA-256 |
| --- | --- |
| `probe.exe` | `f61db636be55dd85ba7a0f764b52132ee37d717ba764a42bb2c8d45709c2037d` |
| `normal.log` | `fc31d09017695f21e3b42155d031448a5367499f57fd30a462423fc4057ad2e6` |
| `dpi.log` | `e067473c6ff119f2def79d736e5f78e47a0f522362cbfb5f185bdd68c0ef7621` |
| `link-preflight.log` | `a3dc73d91a28e22b3782d814110fe59152cb7a2159be31d63a60242678eefc44` |
