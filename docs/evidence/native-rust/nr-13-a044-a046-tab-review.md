# NR-13 A044–A046 열린 탭 사이 승인 격리

기준은 87e666c8e7d408fb15c926f63af4493b3aa39da8이다. 동일한 바이트를 가진 별도 합성 문서 두 개를 실제 Win32 창의 탭으로 연다. 각 HWP 및 HWPX에서 첫 탭의 단색 배경, 바탕쪽 지정, 바탕쪽 삭제의 기존 확인 창을 차례로 호출한다. 창이 열려 있는 동안 둘째 탭의 실제 탭 컨트롤에 마우스 메시지를 보내고, 확인 버튼 명령을 보낸다. 둘째 탭의 활성화와 승인 거절을 각각 검사한다. 양쪽 탭의 문서 버전, 메모리 직렬화, Undo 상태 및 디스크 원본을 비교한다. 시험 전용 직렬화 관측을 추가했으며 제품 배선은 변경하지 않았다.

## 재현

고정 준비 엔진 14adbbf83c779371의 255개 패치와 기존 Windows GNU Rust 1.93.1, LLVM-MinGW, 동일 기능 플래그의 오프라인 캐시를 재사용한다. TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE을 합성 위치로 설정한다. 비활성 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
& $testExe --exact window::window_tabs_test::native_page_agent_approval_rejects_other_tab_during_review --ignored --test-threads=1 --nocapture
```

$testExe는 Cargo에서 출력한 앱 시험 바이너리다. 실제 사용자 문서, 제공자, 한글 2024는 사용하지 않는다.

오프라인 표적 빌드 및 격리 실행 종료 0. 시험 1건 통과·0건 실패·463건 필터 제외. 로그 build/g124/a044-a046-tab-window.log SHA-256 CD8965C5A7AB18D715218529C562117585566613E80B5F956E4B8146ACBBBD99. 초기 실행에서 형식 간 종료 메시지와 데스크톱 조기 닫기가 시험을 실패시켰다. 최종 실행은 창 사이 WM_QUIT을 비우고 독립 libtest 프로세스가 종료될 때 데스크톱을 회수한다.
