# N015 837c95c2 직접 본문 사각형 선택 경계

제품 기준은 `837c95c2850e6506caef52c67934fed1a50001be`다. Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용했다. 잠금 파일과 패치가 일치하는 로컬 의존성만 읽어 현재 래퍼·앱 라이브러리·Win32 테스트를 다시 빌드했다.

직접 본문 사각형 하나만 검사한다. 페이지 투영이 제공하는 경계로 보낸 실제 Win32 클릭과 Ctrl+클릭은 동일한 직접 본문 소유 주소를 선택한다. 다른 탭으로 전환하고 닫아 원래 탭으로 돌아올 때 사각형의 일시 선택이 해제되는 순서를 확인한다. 명시적으로 다시 선택하고 창을 닫은 뒤 다른 프로세스에서 동일 문서를 열어, 현재 저장 계약에서 지원하지 않는 사각형 포커스가 복원되지 않는지 확인한다. 새 프로세스에서 선택을 만들고 같은 경로에 외부 바이트를 놓은 뒤 다시 열어 이전 주소가 활성화되지 않는지 확인한다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --locked --offline --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
& $testExe --exact window::window_tabs_test::root_rectangle_boundary_keeps_only_live_single_selection --nocapture --test-threads=1
```

비표시 Win32 데스크톱과 worktree의 별도 TEMP/TMP에서 합성 HWP 다음 HWPX를 실행한다. 그룹, 회전, 수식, PNG 복원 및 G091 복구는 범위 밖이다. 생산 앱 코드와 선택 저장 형식은 변경하지 않았다.

최종 표적 1건이 종료 코드 0으로 통과했다. 두 형식의 창에서 소유 주소·포커스와 탭 전환 순서를 확인했고, 새 프로세스와 외부 교체본은 이전 선택을 활성화하지 않았다. 합성 문서 바이트를 확인했으며, 검수 실행 파일 SHA-256도 실행 전후 같았다. Windows는 전용 자식 종료까지 데스크톱 핸들을 유지했다. [실행 로그](nr-25-n015-837c95c2-rectangle.txt)
