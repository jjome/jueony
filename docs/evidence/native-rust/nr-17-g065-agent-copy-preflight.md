# NR-17 G065 승인 편집의 같은 형식 사본 사전 검사

고정 기준은 `b3d0c0a6831125c58af32c43925d8e968d19894b`이다. 기준의 실제 Win32 승인 경로는 `Preview::apply_agent_tool_review` → `WindowAgentReview::apply` → 승인된 도구 묶음으로 이어진다. 승인 라운드, 편집기·문서·리비전, 현재 선택과 슬롯, 문단 해시를 확인한다. 기존 편집 도메인은 대체를 역순으로 적용하고 실패하면 체크포인트를 복원하며 성공한 묶음에 실행 취소 한 단계를 기록한다.

승인과 기존 편집 도메인 사이에 같은 형식의 임시 사본 검사를 추가했다. 현재 메모리 상태를 HWP 또는 HWPX로 인코딩해 새 편집기에 열고 원본과 페이지 구조를 대조한다. 같은 요청을 사본에 적용한 뒤 임시 폴더의 새 경로에 저장하고 별도 편집기에서 다시 연다. 페이지 개수와 각 페이지의 텍스트, 글꼴·배치, 표·셀, 그림 정보가 일치해야 활성 문서를 변경한다. 저장과 재열기·구조 검증 실패는 각각 별도의 오류로 표시된다. 변경 없는 승인에는 사본 검사를 생략한다.

합성 양형식 회귀에는 별도 읽기 전용 원본과 활성 업무 파일, 편집 범위 밖 2×2 표를 사용한다. 임시 저장 대상 선점과 잘못된 파일의 재열기 실패를 주입하고 활성 버전·파일 연결·페이지 구조·Undo가 유지되는지 확인한다. 실제 승인 진입점의 정상 적용 후 한 번의 Undo로 원래 페이지 구조를 복원한다. 두 디스크 파일 바이트와 원본의 읽기 전용 속성도 대조한다.

고정 엔진 `51a97fdb577378f1`의 패치 254개 해시를 대조했다. `TEMP`와 `TMP`에 worktree의 `build/g065/profiles` 절대 경로를 설정한다. 검증은 외부 공급자, 실제 계정 또는 사용자 업무 파일을 사용하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/n044/target --bin jueony-editor-native -- agent_review::tests --nocapture
```

Agent 도메인 표적 20건이 통과했다. 실행 로그는 `build/g065/agent.log`에 있다.

동일 명령에 `--features native-isolated-desktop-tests`를 추가해 빌드한 뒤, 비표시 데스크톱을 만들 수 있는 Windows 호스트에서 `--exact agent_review::desktop_tests::owned_agent_review_returns_focus_and_dispatches_only_live_confirmations --ignored --nocapture`로 실행했다. 실제 모달의 취소, 현재 문서 변경, 승인 적용 및 포커스 복귀 회귀 1건이 통과했다. 로그는 `build/g065/desktop-build.log`와 `build/g065/desktop.log`에 있다. 대형 실제 문서의 지연과 별도 Session 전환 통합은 이 실행에서 측정하지 않았다.
