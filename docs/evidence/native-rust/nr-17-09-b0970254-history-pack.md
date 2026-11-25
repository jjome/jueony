# NR-17/09 작업 12 · 독립 이력 pack 경계

기준 `b097025447f803d12b454d9433b40eedbad8bcca`. `History::pack_versions`는 유지보수 워커가 별도의 저장소 핸들로 호출하는 동기 경계다. 문서·형식 하나의 불변 버전 참조에서 최대 384개 참조 및 객체, 객체 본문 합 최대 32MiB를 검증한다. 상한을 넘으면 pack 게시 전 실패한다. 일반 저장 잠금과 별개인 잠금으로 pack 게시를 직렬화한다. 동시에 저장된 버전은 열거 시점에 보이는 경우만 현재 pack에 들어가며 일반 저장으로 계속 읽을 수 있다.

고정된 `gix-pack 0.74.2`의 로컬 공식 소스에서 공개 `Entry::from_data`, `FromEntriesIter::new`, `Bundle::write_to_directory`를 대조했다. 객체 해시를 다시 확인하고 V2 비델타 pack을 Gix의 검증 및 인덱스 작성 경로로 게시한다. 참조와 loose 객체를 유지하므로 GC, 삭제, 용량 절감과 같은 효과는 이 작업의 검증 범위에 포함되지 않는다. 자동 예약과 제품 저장 호출 연결은 별도 작업이다.

Rust 1.93.1 Windows GNU 오프라인 잠금으로 이력 crate 시험 7건 통과, 2건 기본 제외. 별도 재열기 자식도 1건 통과했다. 기존 합성 HWP/HWPX의 선택 버전을 pack과 refs만 복사한 새 저장소에서 바이트 단위로 다시 읽었다. 일반 저장 잠금을 잡은 상태에서도 pack이 완성됐고, 같은 문서의 다른 쓰기·읽기를 함께 실행한 뒤 새 버전 재열기도 통과했다. 별도 시험에서 pack 디렉터리를 차단해 실제 `Bundle::write_to_directory` 오류를 확인하고, 장애물을 치운 뒤 양형식 loose 버전 원문을 비교했다. 사용자 이력과 host Git 실행은 사용하지 않았다.

```powershell
cargo test --manifest-path apps/editor-native/document-history-gix/Cargo.toml --offline --locked -j 2 -- --test-threads=1
cargo metadata --manifest-path apps/editor/native-storage-tests/Cargo.toml --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu
cargo metadata --manifest-path apps/editor-native/Cargo.toml --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu
```

두 metadata 명령은 종료 코드 0이었다. 앱 전체 링크 및 용량·성능 비교는 수행하지 않았다. 전용 캐시와 로그는 `build/nr17-pack`이며 `test.log` SHA-256은 `2948e623f0c537060f12821f0f6aa95547a98d8b493b860a57486a4c8ecc6a2c`이다.
