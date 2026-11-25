# NR-17 작업 12 · 자동 이력 재시작 표적 준비

기준 `2e837f77618eb56a0d72b6ffedad890265fc0fcd`. 공식 준비 엔진 `2d33cc40da36477e`의 패치 256개 이름과 SHA-256을 기준 트리에서 대조했다. 준비 엔진은 작업 01 등 다른 작업트리의 임시 출력이 아니라 원래 작업 폴더의 공식 소스에서 읽기 전용으로 복사했다. 준비 경로는 이 작업트리의 `build/rhwp-wrap/pinned-rhwp`다. 이전 255패치 사본은 같은 무시 경로의 `nr17-restart-previous-rhwp`로 옮겨 보존했다. 준비 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다.

이 작업트리의 기존 오프라인 registry를 `build/nr17-restart-2e837f77/cargo`에 복사했다. 복사가 끝난 뒤 Windows GNU Rust 1.93.1로 다음 잠금 해석을 실행했고 종료 코드 0이었다. 타입 검사 및 제품 시험은 시작하지 않았다.

```powershell
cargo metadata --manifest-path apps/editor-native/Cargo.toml --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu
```

초기 호스트 조회에서 컴파일 관련 프로세스 10개와 가용 메모리 759,896 KiB가 관측됐다. 컴파일러를 시작할 수 있는 단일 조건부 호스트 명령은 자동 승인 검토에서 2GiB 조건의 단위가 불명확하다고 판단해 거절됐다. 이후 컴파일 명령 없이 메모리에 단위 변환을 명시한 별도 호스트 조회를 실행했다. 약 1분간 8개 표본에서 컴파일 프로세스 9–10개, 가용 물리 메모리 1,731,416,064–3,841,536,000바이트였다. 두 조건이 함께 만족한 표본은 없어서 후보의 신규 컴파일·링크와 정규 시험을 미실행으로 남겼다.

재개 범위는 다음 명령 한 건이다. 전용 `CARGO_HOME`, `CARGO_TARGET_DIR`, 폐기 프로필 및 기존 GNU 링크 가드를 사용한다. 호스트 컴파일 0개와 가용 물리 메모리 2GiB 이상을 확인한 뒤 진행한다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --offline --locked -j 1 automatic_history::tests::native_workspace_automatic_history -- --exact --nocapture --test-threads=1
```

HWPX 재인코딩 지문 및 이전 이벤트 복구 여부는 미확인이다. 제품 소스상 기존 파일의 영구 ID에 쓰는 저장 전 지문과 새로 인코딩한 바이트를 넘기는 검증 저장 뒤 콜백은 구분된다. 이전 바이트가 필요하다는 실제 결과가 확인되면 기존 파일 바인딩의 검증된 읽기 경계에서만 대조할 수 있다. 새 문서 내용 덮어쓰기나 제품 동작 수정은 수행하지 않았다.

| 로컬 로그 | SHA-256 |
| --- | --- |
| `pin.log` | `ec893275a6adffa5d7d196b4c9fc90f5af4e7db894f2a8592c00cd33c5057578` |
| `metadata.json` | `6205dba87f5b20c0ae8c4fe299cf4d2b46dd5c788d66d4866fe713a3dfa8ecc6` |
| `host-gate.log` | `0f1b7b38dc023def318717829d205a403015c735cdc2e0c090a58ea1d65a63be` |
