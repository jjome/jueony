# NR-12 / NR-21 G125 내부 쪽 배치 감사

기준은 `a702a5b93368fc6cf1f5126c3ec8a5a22bee4b24`이고 후보는 `codex/g125-agent-a702a5b9`에 있다. 준비 엔진 `2d33cc40da36477e`의 매니페스트를 로컬 패치 256개의 SHA-256과 대조했다.

Win32 미리보기에서 내부 요청을 캡처할 때 현재 표시 중인 물리 쪽의 0 기반 반열린 범위, 에디터 인스턴스, 문서 버전을 묶는다. 조회 시 다시 대조하고 기존 GUI 쪽 감사 및 CLI와 공유하는 배치 감사를 호출한다. 결과는 요청 쪽의 경고 종류, 모델 셀 소유 주소, 행·열 범위, 경계 좌표 및 검사 한도로 제한한다. 셀 넘침의 텍스트 및 문자 범위는 결과 타입에 포함하지 않는다.

오프라인 재현 명령은 다음과 같다. Windows GNU 도구와 무시 경로의 256패치 캐시를 사용한다. `APPDATA`와 `LOCALAPPDATA`는 무시 경로 안의 시험용 디렉터리로 지정한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests g125_agent_current_page_lookup_does_not_edit -- --nocapture --test-threads=1
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --lib --features native-isolated-desktop-tests,model-loopback-tests g125_audit_matches_overflow_to_the_physical_page_and_table -- --nocapture --test-threads=1
```

합성 문서는 두 쪽에 각각 1×2 병합 표를 두고 두 번째 쪽 표의 폭만 줄인다. 표적은 HWP/HWPX를 각각 열어 첫 쪽의 넘침 없음, 두 번째 쪽의 정확한 셀 주소·행·열·좌표, GUI 경고 일치, 다른 쪽·복수 쪽·잘못된 범위·오래된 리비전·다른 에디터 거절을 검사한다. 조회 전후 리비전, 인코딩, 디스크 원본과 Undo/Redo의 비어 있는 상태를 비교한다.

두 표적 모두 1건 통과했다. 내부 조회는 별도 합성 본문에서 같은 쪽에 실제 편집을 적용한 후 이전 리비전을 거절하는 것도 확인했다. 공유 감사 회귀는 HWP/HWPX에서 각각 첫째와 둘째 쪽의 표를 좁혀 정확한 경고 소유자와 나머지 쪽의 경고 없음을 확인했다. 실행 로그는 작업트리의 `build/rhwp-wrap/g125-agent/agent.log`와 `build/rhwp-wrap/g125-agent/shared-audit.log`에 있다.

새 공개 메뉴, 외부 모델, 독립 한글 앱은 이번 범위 밖이다.
