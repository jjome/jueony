# NR-24 파일 비교 위치 이동

기준은 `06659d4337b3b3b61eb58a2a9cdb3069ec6dc14a`다. 파일 비교창의 두 결과 칸 아래에서 현재 문서의 변경 문단, 정렬 변경 및 평면 표 셀을 고른 뒤 **현재 문서로 이동**을 누른다. 위치 목록은 최대 256개를 표시한다. 현재 문서에 상대 위치가 없는 추가 문단은 목록에서 제외한다. 상대 파일은 조회용 호스트에만 열린다.

창 명령은 활성 탭을 다시 확인한다. Preview는 비교 때의 현재 버전을 대조한 뒤 `resolve_destination`에 두 호스트를 넘기고 `Before` 위치만 사용한다. 기존 본문·셀의 첫 문자 캐럿과 쪽을 적용하고 TSF와 화면을 동기화한다. 비교창을 닫으면 위치를 적용하지 않는다.

Windows GNU Rust 1.93.1과 기존 오프라인 의존성으로 제품 `main.rs`를 `rustc --crate-type bin --emit metadata`로 검사했다. 별도 표적 하니스는 `comparison_text.rs`를 그대로 포함해 `display.exe --test-threads=1 --nocapture comparison_text::`로 실행한다. HWP/HWPX 합성 파일에서 본문 주소, 추가 전용 문단 제외, 정렬 주소, 평면 표 2행 1열, 변경된 버전 및 닫힌 상대 거절을 검사한다. 표 비교는 원본 파일 바이트, 두 인코딩과 빈 Undo 이력도 대조한다.

작업트리의 무시 경로 `build/rhwp-wrap/nr24-compare-jump`에 하니스·명령 스크립트와 로그가 있다.

## 파일 메뉴 진입점 회귀

`run_file_command`가 이미 `file_prompt`를 설정하고 TSF를 정리한다. 비교 명령의 같은 플래그 검사는 제거했다. 바깥 재진입 가드와 비교창 승인 시점의 탭·버전 검사는 유지한다.

회귀는 메뉴가 호출하는 `run_file_command`에 `FileCommand::CompareBody`를 전달한다. 격리 데스크톱에서는 Shell 선택기의 폴더 변경 콜백을 받지 못해 실제 Shell 선택 완료를 확인할 수 없었다. 테스트에서만 선택기의 결과로 합성 절대 경로 또는 취소를 공급한다. 파일 열기와 비교, 목록·닫기·이동을 처리하는 HWND는 정규 코드를 사용한다. 탭 교체는 모달 중 기존 테스트 헬퍼로 강제한다.

정규 Windows 빌드 환경에서 다음 표적을 실행한다. 이 작업트리에서는 기존 오프라인 Rust 캐시를 재사용한 `menu-isolated.ps1`로 해당 표적을 실행했다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests window::comparison_test::compare_body_menu_selects_cell_in_both_formats -- --ignored --exact --nocapture
```

`menu-isolated.log` 결과는 1건 통과다. HWP와 HWPX 각각에서 선택 결과 취소, HWND 비교창 취소, 2행 1열로 이동, 탭 교체 후 늦은 승인 거절, 문서 버전과 원본 파일 바이트 보존을 확인했다. 두 형식은 종료 시의 `WM_QUIT`가 다음 창에 전달되지 않도록 별도 메시지 큐에서 실행한다.
