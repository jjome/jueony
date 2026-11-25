# NR-12 / NR-21 G125 현재 쪽 표 넘침 읽기 제안

통합 기준 `7d98fa29c0f08b3ab84a44a967a1620e014ad1c9`, 원본 후보 `d67908a721402b4fe587dde4c3c9e1aa4a1d7b79`, 통합 ref `codex/g125-agent-menu-7d98fa29`. `document_menu.rs`의 enum과 테스트 매핑에서 A042 1659 옆에 G125 1660을 추가했다. 기준과의 메뉴 차이는 G125의 enum·메뉴 항목·테스트 매핑 세 줄이다. 기존 1653–1659, OCR 1803, 로컬 감사·경고 이동 항목을 유지했다.

기존 표시 쪽 감사에서 셀 텍스트 넘침 한 건의 종류, 0 기반 쪽·셀 소유 주소·행열 범위, 쪽 기준 DIP 경계만 고정 전송 문구에 넣는다. 셀 검사가 한도에 걸리지 않고 넘침 경고가 정확히 한 건이며 좌표가 유한할 때만 진행한다. N045 확인에 표시한 고정 문구를 사용하고, 원문·문자 범위·원본 경로·다른 쪽·참고 자료·도구 정의는 포함하지 않는다.

전송 직전과 결과 표시 승인 전후에 탭, 문서/리비전, 표시 쪽을 대조한다. 응답은 일반 텍스트만 허용한다. 별도 표시 확인을 거쳐 응답을 읽을 수 있으며 그 경로에는 편집 또는 업무 채팅 기록 동작이 없다.

고정 엔진 `2d33cc40da36477e`의 256개 패치 SHA-256을 준비 매니페스트와 비교했다. 폐기용 `APPDATA`·`LOCALAPPDATA`와 기존 오프라인 캐시를 사용하고 링크 전에 가용 메모리 2GiB 조건을 확인한다.

```powershell
$common = @('--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target')
cargo check @common --bin jueony-editor-native --test native_r10_context_boundary
cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests g125 -- --include-ignored --nocapture --test-threads=1
cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests win32_menu_ids_match_only_genuine_menu_commands -- --nocapture
```

정규 바이너리와 R10 타입 검사, G125 표적 2건, Win32 메뉴 매핑 1건이 통과했다. 합성 HWP/HWPX 각각에서 동의 취소 시 요청이 없고, 승인한 요청에는 현재 쪽 셀 주소와 기하만 있으며 도구가 없음을 확인했다. 결과 표시 취소, 응답 대기 중 쪽 변경, 편집 도구 응답 거절 후에도 버전·메모리 내 인코딩·디스크 원본·Undo가 보존됐다. 내부 표적은 탭/에디터와 리비전 불일치 및 빈 Undo/Redo도 확인했다.

통합 표적 로그는 작업트리의 `build/rhwp-wrap/g125-menu-7d98fa29/check.log`, `g125.log`, `menu-id.log`에 있다. 이 결과는 정상 9680 suite와 별개다. 실제 외부 서비스와 독립 한글 앱은 사용하지 않았다.
