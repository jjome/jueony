# NR-18 R06 연결 폴더 창의 활성 업무 확인

기준 `b98046b896f8b44db5a0f1334011d281d84f32a6`. 정상 업무 관리 창의 연결 폴더 명령이 캐시된 활성 업무 ID를 넘긴 뒤 폴더 창이 스냅샷을 새로 읽는다. 이전에는 개별 폴더 행에서 들어올 때만 활성 업무를 확인했다. 이 때문에 다른 저장 핸들이 활성 업무를 전환하면, 일반 연결 폴더 명령이 이전 업무의 창을 최신 스냅샷으로 열어 해당 업무에 대한 후속 연결 변경을 허용할 수 있었다. 잠금 안의 스냅샷 바이트 비교는 새로 읽은 저장소를 사용하므로 이 UI 선택 불일치를 검출하지 않는다.

일반 진입점에서도 다시 읽은 활성 업무 ID가 표시 중이던 업무와 같을 때만 폴더 창을 연다. 거절 시 부모 업무 창은 다시 읽은 업무·채팅·인라인 폴더를 표시한다. 기존 JSON 잠금, 비교, 원자 게시는 공유 저장소에 그대로 있다.

회귀에는 동명 업무 두 개, 서로 다른 연결 폴더, 두 저장 핸들을 사용한다. 다른 핸들이 활성 업무를 바꾸고 새 채팅을 활성화한 뒤, 과거 업무의 연결 폴더 명령이 모달 생성 전에 실패하는지 검사한다. 최신 활성 채팅과 양쪽 폴더 연결, 스냅샷 전체 바이트가 유지되어야 한다.

소스 대조와 `git diff --check`를 수행했다. 병행 링크가 끝난 뒤 실행할 첫 표적은 아래와 같다. 이후 격리 Win32에서 부모 창의 목록 및 상태 안내가 갱신되는지 확인한다. 이번에는 새 Rust 빌드나 모달을 실행하지 않았다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native folder_manager_rejects_a_workspace_deactivated_by_another_store -- --nocapture
```

후속 검증은 구현 커밋 `73ec5688a8e3f1e529dc65b356ce6b6f4f9665a9`에서 Windows GNU Rust 1.93.1, 고정 엔진 `2d33cc40da36477e`의 오프라인 캐시와 단일 코드 생성 단위로 실행했다. 후보의 제품 대화상자 모듈과 테스트 본문을 사용하고, 다른 대화상자 테스트를 제외한 소형 하니스에 캐시된 실제 `WorkspaceStore`를 연결했다. 제품 대화상자와 동반 모듈의 컴파일 및 독립 링크가 통과했다.

`workspace_dialog::tests::folder_manager_rejects_a_workspace_deactivated_by_another_store --nocapture --test-threads=1`은 1건 통과, 실패 0건(0.13초)이었다. 모달 생성 전에 이전 업무가 거절되고, 갱신된 활성 채팅·두 폴더 연결과 JSON 바이트가 유지됐다. `build/rhwp-wrap/r06-folder-73ec5688/run.ps1` 및 `run.log`에 재현과 결과가 있다. 전체 GUI 링크와 부모 창의 실제 목록 갱신은 이번에 실행하지 않았다.
