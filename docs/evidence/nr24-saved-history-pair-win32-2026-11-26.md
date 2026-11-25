# NR-24 Win32 저장본 두 개 비교

기준은 로컬 main `27f4e0e9`다. 왼쪽 **이력**에서 한 행을 선택하고 **현재본과 비교**를 누르면 기존 현재 문서와 저장본 비교가 열린다. **두 저장본 비교**를 누르면 첫 행이 기준 저장본이 되고 비교 저장본 선택기가 열린다. 두 번째 목록에서 기준 행은 제외한다. 두 개 미만인 경우에는 두 저장본 비교를 비활성화한다.

선택기의 확정 시점마다 활성 탭, 현재 문서 버전, 업무 상태 리비전을 다시 확인한다. 두 번째 확정 뒤에는 `compare_workspace_versions`로 정확한 Git 버전 두 개를 읽는다. 결과창의 제목과 두 머리말은 기준·비교 저장본을 구분하며 각 칸에 해당 버전 이름, 본문 및 평면 표 좌표를 표시한다. 저장본 결과창에서 현재 탭의 위치를 이동하는 동작은 제공하지 않는다.

합성 HWP와 HWPX에서 보통 저장으로 Git 버전 두 개를 만들고 왼쪽 버튼에 실제 `BM_CLICK`을 보낸다. HWND 목록에서 행을 선택하고 첫 목록 취소, 둘째 목록 취소, 기준·비교 이름 및 두 칸의 2행 1열, 닫기 뒤 현재 문서 버전·캐럿 보존, 둘째 목록에서 업무 또는 탭을 전환한 뒤 승인 거절, 디스크 원본과 Git 버전 목록 보존을 대조한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests history_pane_compares_two_saved_versions_in_both_formats -- --test-threads=1 --nocapture
```

격리 데스크톱에서 새 양형식 표적과 기존 비교 회귀 세 건이 통과했다. 로컬 오프라인 명령은 `build/rhwp-wrap/nr24-history-pair-win32/run.ps1`, 최종 결과는 같은 디렉터리의 `win32-checked.log`다. 이름 저장과 복원은 별도 후속 범위다. 정규 릴리스 빌드 및 전체 테스트는 실행하지 않았다.
