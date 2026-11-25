# NR-22 N035 연결 HWP/HWPX 전경 갱신

기준 커밋은 `80ce5841e723bfbe2e8875604343f5902248040d`다. 연결 자료 선택 창에서 HWP 또는 HWPX 한 파일을 명시 선택하고 검색한 동안에만 5초 간격 Win32 타이머가 기존 권한 검사와 읽기 전용 스냅샷을 사용한다. 검색 전에는 읽지 않는다. 업무 또는 채팅이 전환되거나 연결이 철회되면 결과와 미리보기를 비우고 자동 읽기를 중단한다.

SHA-256과 Windows 파일 ID가 바뀌거나 원본을 읽을 수 없으면 이전 결과를 즉시 숨긴다. 동일 상태를 연속 두 번 관측하면 기존 수동 갱신 경로로 현재 원본을 다시 확인해 검색한다. 연속으로 관측한 중간 판본은 색인에 반영하지 않는다. 동일 바이트를 가진 다른 파일도 기존 인용을 만료시킨다. 최종 승인 전후에도 업무 범위, 파일 ID 및 SHA-256을 확인한다.

이 첫 적용 범위는 단일 파일 선택 창이다. 다중 자료는 기존 수동 갱신을 사용한다. 자동 갱신은 동기식이며 선택 파일 하나를 매번 읽고 해시를 계산한다. 기존 32 MiB 상한을 사용하며, 큰 문서의 UI 응답 시간은 측정하지 않았다. 창이 닫히면 타이머 수명이 끝난다. 디렉터리 감시, 재귀 검색, 본문 저장, 외부 모델 호출은 이 경로에 없다.

Windows GNU에서 256패치 엔진 `2d33cc40da36477e`를 준비하고 다음 표적을 직렬 실행한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_ -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes -- --test-threads=1 --nocapture
```

Win32 테스트는 실제 대화상자 프로시저에 합성 `WM_TIMER`를 보내 간격을 기다리지 않고 동작을 재현한다. 단일 HWP/HWPX 경로만 읽는지, 두 변경이 한 번의 갱신으로 합쳐지는지, 잠금과 동일 바이트 교체가 이전 인용을 만료시키는지, 업무 전환 및 연결 철회 후에 추가 읽기가 없는지 검사한다. 별도 승인 시험에서는 검토 중 원본 교체 시 모델에 넘길 데이터의 생성이 거절되는지 확인한다.

검사 기록은 `git diff --check` 통과, 기존 `package-27e4b1bc` 캐시의 Windows GNU 라이브러리를 사용한 소형 하니스 `rustc --test --emit=metadata` 통과다. 하니스는 작업트리의 `clipboard.rs`, `reference_approval.rs`, `reference_selection_dialog.rs`를 가져온다. 링크 재시도 당시 가용 물리 메모리가 1,799,224 KiB와 1,164,840 KiB였으므로 2 GiB 기준에 따라 테스트 바이너리 실행을 보류했다.
