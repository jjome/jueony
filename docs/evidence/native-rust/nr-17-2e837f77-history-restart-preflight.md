# NR-17 작업 12 · 자동 이력 재시작 표적 준비

기준 `2e837f77618eb56a0d72b6ffedad890265fc0fcd`. 공식 준비 엔진 `2d33cc40da36477e`의 패치 256개 이름과 SHA-256을 기준 트리에서 대조했다. 준비 엔진은 작업 01 등 다른 작업트리의 임시 출력이 아니라 원래 작업 폴더의 공식 소스에서 읽기 전용으로 복사했다. 준비 경로는 이 작업트리의 `build/rhwp-wrap/pinned-rhwp`다. 이전 255패치 사본은 같은 무시 경로의 `nr17-restart-previous-rhwp`로 옮겨 보존했다. 준비 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다.

이 작업트리의 기존 오프라인 registry를 `build/nr17-restart-2e837f77/cargo`에 복사했다. 복사가 끝난 뒤 Windows GNU Rust 1.93.1로 다음 잠금 해석을 실행했고 종료 코드 0이었다. 타입 검사 및 제품 시험은 시작하지 않았다.

```powershell
cargo metadata --manifest-path apps/editor-native/Cargo.toml --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu
```

초기 호스트 조회에서 컴파일 관련 프로세스 10개와 가용 메모리 759,896 KiB가 관측됐다. 컴파일러를 시작할 수 있는 단일 조건부 호스트 명령은 자동 승인 검토에서 2GiB 조건의 단위가 불명확하다고 판단해 거절됐다. 이후 컴파일 명령 없이 메모리에 단위 변환을 명시한 별도 호스트 조회를 실행했다. 약 1분간 8개 표본에서 컴파일 프로세스 9–10개, 가용 물리 메모리 1,731,416,064–3,841,536,000바이트였다. 두 조건이 함께 만족한 표본은 없어서 후보의 신규 컴파일·링크와 정규 시험을 미실행으로 남겼다.

대조할 표적은 아래 명령으로 실행한다. 실제 재실행에서는 전용 `CARGO_HOME`, `CARGO_TARGET_DIR`, 폐기 프로필 및 LLVM MinGW를 사용했다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --offline --locked -j 1 automatic_history::tests::native_workspace_automatic_history -- --exact --nocapture --test-threads=1
```

HWPX 재인코딩 지문 및 이전 이벤트 복구 여부는 미확인이다. 제품 소스상 기존 파일의 영구 ID에 쓰는 저장 전 지문과 새로 인코딩한 바이트를 넘기는 검증 저장 뒤 콜백은 구분된다. 이전 바이트가 필요하다는 실제 결과가 확인되면 기존 파일 바인딩의 검증된 읽기 경계에서만 대조할 수 있다. 새 문서 내용 덮어쓰기나 제품 동작 수정은 수행하지 않았다.

| 로컬 로그 | SHA-256 |
| --- | --- |
| `pin.log` | `ec893275a6adffa5d7d196b4c9fc90f5af4e7db894f2a8592c00cd33c5057578` |
| `metadata.json` | `6205dba87f5b20c0ae8c4fe299cf4d2b46dd5c788d66d4866fe713a3dfa8ecc6` |
| `host-gate.log` | `0f1b7b38dc023def318717829d205a403015c735cdc2e0c090a58ea1d65a63be` |

## 제품 경로 재실행

기존 LLVM MinGW 환경(`scripts/Build-RhwpWrap.ps1`의 링커, CC, AR 및 GNU 런타임 경로)을 적용하고 위 표적을 실행했다. Windows GNU Rust 1.93.1, 공식 256패치 준비 엔진, 이 작업트리의 오프라인 인덱스와 타깃 디렉터리를 사용했다. `TEMP`와 `TMP`도 작업트리의 폐기용 `scratch`로 지정했다. 실행 직전 가용 메모리는 4,852,056,064바이트, 활성 링커는 0개였다. 다른 Rust 컴파일러의 존재 자체는 시작 조건에 포함하지 않았다. 첫 실행은 MinGW 경로가 빠져 `dlltool.exe` 오류로 종료 코드 101이었다.

정확한 제품 `--lib` 재시작 표적은 종료 코드 0이었다. 컴파일과 링크는 15분 28초, 시험 본문은 1.65초였다. 1건 통과, 0실패, 214건 필터링. 하나의 시험에서 합성 HWP와 HWPX를 모두 처리했다. 최초 실제 저장 뒤 Git writer를 실패시켜 pending 이벤트를 확인하고, 편집기와 workspace store를 재생성한 뒤 같은 영구 ID로 재저장했다. 재저장한 파일의 실제 바이트와 해당 Git 이벤트에서 읽은 바이트가 일치했다. 외부 교체 후에는 기존 세션의 저장이 거절되고 교체 파일 바이트가 유지됐으며, 재열기 뒤 새 ID에만 이력이 기록됐다.

이 시험은 최초 저장과 재시도 바이트가 같으면 기존 이벤트 복구, 다르면 기존 pending 유지와 새 이력을 검증한다. 시험 출력에 형식별로 실행된 분기가 표시되지 않아 HWPX 재인코딩의 바이트 동등 여부는 미계측이다. 앱 프로세스 재시작, Win32, 미저장 편집이 있는 상태는 이 표적의 범위 밖이다. 제품 수정은 없었다.

| 로컬 로그 | SHA-256 |
| --- | --- |
| `restart-mingw-test.log` | `8809c9af4eb575f82cea92c2fbf5d8fb012dfb0e7ba0775f02119fae1c3fc477` |
| `restart-run-gate.log` | `32c33ee21e97c33cb4178a333c15f37e66eb4d40a5b669d97a841b2500051ea9` |
| `restart-test.log` | `9fedd8cd8d0fa0cf9da6e5072be3658f1f822c4dfd714127b0261774418e2a3a` |

## 형식별 첫 재저장 계측

동일 로컬 제품 기준 `2e837f77` 및 캐시에서 테스트 출력만 추가하고 같은 `--lib` 표적을 재실행했다. 시작 시 가용 메모리 2,769,031,168바이트, 활성 링커 0개. 종료 코드 0, 1건 통과, 214건 필터링, 시험 본문 1.91초.

| 형식 | 바이트 일치 | 실패 이벤트 ID 복구 | 최초 저장 SHA-256 | 첫 재저장 SHA-256 |
| --- | --- | --- | --- | --- |
| HWP | true | true | `e0bde5ee14c7cebfb53eedce5ed50ef9a13eeb213fc19bdddd39acb8fc0999a9` | `e0bde5ee14c7cebfb53eedce5ed50ef9a13eeb213fc19bdddd39acb8fc0999a9` |
| HWPX | false | false | `0516dcb919e514ca005ea8594200b8b096834b66d33e41235c0589da5374c8ca` | `2826f6aebcac8d4295ae2a1d6c6ed8f0ba2307976f81632388e6c6467834915b` |

HWPX의 기존 pending 파일은 최초 바이트의 SHA-256을 경로에, 이벤트 ID를 본문에 저장한다. 정상 재저장은 새로 인코딩한 바이트를 디스크에 게시한 뒤 콜백에 넘기므로 새 SHA-256에 해당하는 이벤트가 생성되고 기존 pending은 남는다. 해시로 이전 내용은 복원할 수 없다. 덮어쓰기 전에는 `DocumentFile::read_bound`가 현재 파일을 열린 기준 지문으로 검증하여 정확한 원본 바이트를 읽을 수 있다. 그 읽기 결과가 최초 pending의 문서 ID·형식·SHA-256과 일치하는 경우에만 이전 기록의 입력으로 삼을 수 있다. 이 경계는 메모리 편집 내용의 일반 저장 경로와 별개이고 외부 교체를 기존 기록으로 채택하지 않는다. 이미 교체가 끝났거나 바운드 파일이 달라진 경우에는 이 경계에서 과거 바이트를 얻을 수 없다. 재인코딩 차이의 ZIP 항목별 원인은 조사 범위에 포함하지 않았고, 복구 경로도 구현하지 않았다.

로컬 `restart-formats-test.log` SHA-256 `02f20894c49d8b7315836ea7a4bb65aa28f9f929f7fcbcfc5d3b4976dfb27561`.
