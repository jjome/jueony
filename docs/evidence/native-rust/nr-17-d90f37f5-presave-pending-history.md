# NR-17 작업 12 · 덮어쓰기 전 자동 이력 복구

기준 `d90f37f5c10ba508379cc97fa3b5d3af303fc02e`. 기존 Windows GNU Rust 1.93.1 및 LLVM MinGW 오프라인 캐시와 준비 엔진 `2d33cc40da36477e`(256 패치)를 재사용했다. 이전 시험 기준에서 rhwp-wrap 파일과 Cargo 잠금 파일은 동일했다.

일반 재저장의 기존 정책 검수 콜백 안에서, 새 바이트로 파일을 교체하기 전에 기존 바인딩의 업무·영구 ID·형식·바이트 해시와 일치하는 pending을 조회한다. 일치하는 경우에만 기존 바이트를 검증 읽기로 얻고, workspace pending 잠금 아래 Git에 원래 이벤트로 기록한다. 복구는 새 이벤트를 만들지 않고, 실제 새 저장은 자체 이벤트와 바이트를 기록한다. 캐시된 바운드 지문으로 먼저 조회하므로 pending이 없는 경우 원본 파일을 추가로 읽지 않는다.

Git 오류는 기존과 같이 이력 결과로 전달되고 디스크 저장 성공과 분리된다. Git이 계속 실패하는 동안 정상 저장이 기존 원본을 교체하면 그 이전 pending에는 검증 가능한 원본 바이트가 더 이상 없다. 이 경우 이전 이벤트를 기록하지 않는다. Git 외부에 문서 사본을 추가하지 않았다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --offline --locked -j 1 automatic_history::tests::native_workspace_automatic_history -- --exact --nocapture --test-threads=1
```

격리된 `CARGO_HOME`, `CARGO_TARGET_DIR`, `TEMP`와 `TMP`를 사용했다. 최종 시험 시작 시 가용 메모리 5,224,497,152바이트, 활성 링커 0개. 종료 코드 0, 1건 통과, 0건 실패, 219건 필터링, 본문 3.40초. 첫 실행은 기존 Git 잠금 파일 위치에 디렉터리를 다시 만들려는 시험 장치가 충돌해 종료 코드 101이었다. 최종 시험에서는 기존 잠금 파일을 독점 핸들로 열어 쓰기 실패를 유도했다.

- 합성 HWP·HWPX에서 최초 저장 후 Git만 실패시킨 뒤 편집기와 저장소를 닫고 재열었다. 미저장 편집을 추가한 후 정상 저장했다. 원래 이벤트의 Git 바이트는 최초 저장 파일과 같았고, 후속 이벤트의 Git 바이트는 재저장 파일과 같았다. 재열기한 본문은 미저장 편집을 포함했고 기존 pending은 정리됐다.
- 제품이 사용하는 정책 검수 경계에서 파일 보호와 상위 폴더 보호를 각각 저장 승인 뒤 적용했다. 콜백이 실행되지 않았고 디스크와 pending이 유지됐다.
- Git 쓰기가 다시 실패해도 실제 저장 영수증은 반환됐고 기존 pending이 유지됐다. 외부 교체 후 기존 바인딩 저장은 거절됐다. 다시 열고 저장하면 새 영구 ID에만 새 이력이 기록됐고, 이전 pending 바이트를 추정하지 않았다.

전체 앱 빌드와 Win32 인터랙션은 실행하지 않았다. 로컬 로그 `build/nr17-restart-2e837f77/presave-d90f37f5-retest.log`의 SHA-256은 `405fc8b3aeca5e38a1c56e3383d9c80effa2a3aa0f46fbb499e9ecfc99f4da4a`다.
