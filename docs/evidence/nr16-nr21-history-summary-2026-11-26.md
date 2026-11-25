# NR-16 / NR-21 오른쪽 버전 비교 요약

기준은 로컬 main `b470e603`이다. 왼쪽 이력에서 현재본 또는 두 저장본을 비교하고 기존 모달을 닫으면 오른쪽에 요약이 표시된다. 기준·비교 원본 이름, 대표 본문 한 건과 지원되는 평면 표 셀 한 건의 양쪽 위치·값을 표시한다. 본문 내용이 같으면 기존 엔진이 찾은 정렬 또는 굵기 차이를 표시할 수 있다.

현재본 비교에서만 대표 문단·셀의 현재 탭 이동 버튼을 제공한다. 버튼은 측정한 위치를 새로 추정하지 않고 기존 `follow_comparison`을 호출한다. 저장본 두 개 비교의 좌표는 각 저장본 표시 칸에서만 읽을 수 있다.

요약은 별도 HWND로 배치하며 기존 채팅 전사의 텍스트와 채팅 입력을 공유하지 않는다. 탭 또는 문서 버전이 바뀌면 메시지 처리 끝에서 요약을 제거한다. 업무 변경은 정규 명령 또는 요약이 열려 있는 동안의 600ms 확인에서 감지한다. workspace 상태 리비전 변경도 보수적으로 무효화한다. 좁은 창이나 문서 집중 모드에서는 기존 오른쪽 배치 규칙에 따라 접힌다.

재현은 보통 저장으로 생성한 합성 HWP/HWPX와 비활성 테스트 데스크톱을 사용한다. 표적은 이력 버튼부터 실제 Win32 모달과 요약 HWND를 열고, 현재 문단·표 셀 이동과 두 저장본의 표시 전용 경계, 탭·업무·재편집 뒤 제거를 검사한다. 기존 채팅 전사와 원본 파일 바이트도 대조한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --test-threads=1 --nocapture history_pane_compares_two_saved_versions workspace_pane_opens_history_after_normal_save
```

이 작업트리에서는 Windows GNU Rust 1.93.1과 오프라인 캐시로 `build/rhwp-wrap/nr16-nr21-history-summary/run.ps1`을 사용했다. 현재본 및 두 저장본 HWND 표적 2건이 통과했다. 최종 로그는 같은 디렉터리의 `checked.log`다. 정규 릴리스나 전체 테스트는 실행하지 않았다.
