# NR-24 병합 셀 비교 위치

기준은 로컬 main `9bafcb36`이다. 비교 보고서의 병합 셀에 시작 행·열과 병합 범위를 표시한다. 현재본의 한 쪽 레이아웃에서 같은 본문 표와 논리 시작 셀의 영역 하나가 확인되면 이동 대상으로 제시한다. 누르면 양쪽 비교 버전과 현재 탭·업무를 다시 확인하고, 기존 읽기 전용 셀 영역과 일치하는 경우 셀 전체를 강조한다.

병합 셀에서 문자 편집 캐럿을 만들지 않는다. 여러 쪽이거나 정확한 강조 위치를 확인하지 못한 경우에는 비교 주소만 표시한다. 기존 본문과 비병합 표의 위치 이동 및 과거 저장본의 표시 전용 주소를 유지한다.

Win32 회귀는 합성 HWP/HWPX의 가로·세로 병합 표와 같은 표가 포함된 여러 쪽 문서를 사용한다. 왼쪽 이력 버튼으로 정확한 과거 Git 행을 고르고, 모달과 오른쪽 요약의 주소를 확인한다. 오른쪽 버튼을 눌러 기존 조판의 병합 셀 사각형과 강조 좌표를 대조한다. 여러 쪽에서는 이동 버튼 없이 주소와 상태가 남는지 확인한다. 입력 방지, 기존 Undo 한 건, 현재 버전과 디스크 바이트 보존도 대조한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --test-threads=1 --nocapture history_comparison_highlights_merged_cells
```

격리 Windows 명령은 `build/rhwp-wrap/nr24-merged-jump/run.ps1`, 최종 로그는 `checked.log`다. 새 병합 표적과 기존 현재본·두 저장본 비교 회귀를 함께 실행했다. 강조는 실제 HWND 동작 뒤 렌더러에 전달되는 영역을 검사했다. 스크린숏 픽셀 비교, 정규 릴리스 빌드와 전체 테스트는 실행하지 않았다.
