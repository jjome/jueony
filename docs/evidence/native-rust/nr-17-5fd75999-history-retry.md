# NR-17 작업 12 · 정상 저장 뒤 Git 이력 재시도

기준 `5fd75999a10aaebc7ebe4ab5ef1031335e7d76f3`. 기존 `save_document_with_automatic_history`는 디스크 영수증을 만든 뒤 새 파일 지문과 영구 문서 ID를 연결하고 새 이벤트명으로 Git에 쓴다. Git 오류가 반환돼도 바인딩은 남지만 기존 코드에는 실패한 이벤트를 찾을 기록이 없다. 동일 파일 저장을 재시도해도 매번 새 이벤트를 만든다.

후보는 검증된 저장 콜백에서 업무·영구 ID·형식·SHA-256에 해당하는 작은 의도 기록을 먼저 게시한다. 기록 내용은 Git 이벤트 ID이며 파일 본문을 따로 보존하지 않는다. 동일한 바이트의 다음 검증 저장은 같은 이벤트를 쓴다. 기존 이벤트가 이미 Git에 있으면 바이트가 같을 때만 완료 처리한다. Git 성공 뒤에만 의도 기록을 지운다. 재인코딩이나 실제 편집으로 바이트가 달라지면 새 이벤트를 쓰고 이전 누락의 지문과 이벤트는 남긴다. 이 경로는 사용자 문서에 이력 바이트를 다시 쓰지 않는다. 외부 수정은 기존 파일 바인딩의 검증에서 차단된다.

Windows GNU Rust 1.93.1과 전용 오프라인 캐시에서 아래 표적 4건 통과, 종료 0. 새 회귀는 실제 `FileBinding::save_with_history`와 제품이 쓰는 의도 기록 모듈 및 Gitoxide를 연결한다. 기존 문서 저장소의 `jueony-history.lock` 자리에 디렉터리를 만들어 Git 쓰기만 실패시켰다. HWP·HWPX 모두 실제 파일 영수증, 실패 이벤트 보존, 바인딩 및 Git 저장소 재열기, 같은 이벤트로 원문 바이트 기록, 외부 수정 바이트 보존을 확인했다. 테스트의 문서 키는 `doc`이다. 초기 시험에서 더 긴 합성 키와 긴 자동 이벤트명 조합은 Windows Git 참조 잠금 게시에서 OS 오류 3을 반환했다. 그 원인은 확정되지 않았고 참조 인코딩은 그대로다.

```powershell
cargo test --manifest-path apps/editor/native-storage-tests/Cargo.toml --offline --locked -j 2 history_binding:: -- --test-threads=1
```

`build/nr17-pack/retry-storage-writer.log` SHA-256 `dc08e6cc1681f9d00d0a21abf869cc1142721dc97c76d1fd3b15352f1276b425`. 제품 `native_workspace_automatic_history` 회귀에도 실제 영구 ID 확인, 저장소까지 다시 열기, 누락 이벤트 검증을 추가했다. 후보 앱 라이브러리의 기존 캐시 직접 빌드는 `rhwp_wrap`·`windows` 등 소비 의존성의 E0463으로 끝났다. `build/nr17-history-retry/lib.log` SHA-256 `09b0957e23f1865af71b14c9656b1d8b5b383a417e1d7a924d65615c5b3c5169`. 정규 편집기에서 실제 영구 ID 길이와 재인코딩 후 동일 SHA 여부를 대조하는 시험은 미실행이다.
