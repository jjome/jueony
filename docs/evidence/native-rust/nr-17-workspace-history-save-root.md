# NR-17 파일 저장의 업무 루트 검사

기준 `ddfb080f9ea054702b569941ba4e0cfb33afd2e1`. 업무 이력 저장은 현재 파일 바인딩에서 원본 경로를 얻는다. 저장 전 `WorkspaceStore::resolve_work_root_save_parent`로 지정 업무의 루트 ID와 경로, 재분석점을 확인한다. 검증한 디렉터리 핸들은 디스크 쓰기를 거쳐 보관한다. 검증된 디스크 영수증을 받은 뒤, 이력을 기록하기 전에 최신 업무 상태에서 다시 범위를 확인한다. 현재 파일이 타 업무 또는 모든 업무 밖에 있으면 기존 디스크 저장 계약을 따르고 이력 결과만 `WorkRoot(OutsideRoot)`로 반환한다. 외부 수정이나 미확정 디스크 저장은 기존 파일 오류로 반환하고 이력 콜백은 실행하지 않는다.

실제 제품 라이브러리 단일 표적 `document_history::tests::native_workspace_history`가 빈 `PATH`에서 통과했다(1건, 1.59초). 합성 HWP·HWPX에서 정상 저장과 중복 이름, 타 업무 경로, 루트 밖 경로 및 외부 파일 변경을 대조했다. 두 업무에서 같은 문서명과 버전명이 분리됐고 첫 기본 저장은 업무 이력 디렉터리를 만들지 않았다.

후속 일반 저장 연결에서는 `DocumentFileSession::with_save_policy`가 실제 저장 경로의 업무 소유자를 확인한 분기에서 그 소유자만 넘긴다. 기본 저장의 미변경 분기와 업무 밖 저장은 현재 경로를 유지한다. 이후 `Preview`는 디스크 영수증으로 저장 상태를 갱신하고 이력 오류를 별도 안내로 취급한다. 문서 키는 경로나 현재 세션의 `DocumentVersion`을 영구 ID로 쓰지 않고 업무 문서 등록부의 안정된 ID를 사용한다. 자동 이름 후보는 `auto-<UTC 시각>-<저장 이벤트 고유 ID>`다. 같은 저장 이벤트의 재시도는 같은 이름을 사용하고, 별도 성공 저장은 별도 ID를 받는다. 이 규약의 실제 할당·연결은 후속 범위다.

기존 Rust 1.93.1 GNU 환경의 전용 캐시와 준비 엔진으로 재현한다. `CARGO_PROFILE_TEST_DEBUG=0`, `TEMP`·`TMP`는 전용 스크래치로 지정한다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/nr17-history-integration/target --manifest-path apps/editor-native/Cargo.toml --lib document_history::tests::native_workspace_history -- --exact --test-threads=1
```

원시 자료는 `build/nr17-history-root-guard`의 제품 라이브러리 빌드와 표적 로그다. 시험 EXE SHA-256은 `2abf492b047c0ed0c22c71bc1aab1a445fd938c86e904828f92eeab1ad8de94e`, 표적 로그 SHA-256은 `885858729312bd1f5d59616323fe0cd73959b5450da87f919d6154e808cbd514`이다. 공용 창, 설치 자산 및 백그라운드 pack은 변경하지 않았다.
