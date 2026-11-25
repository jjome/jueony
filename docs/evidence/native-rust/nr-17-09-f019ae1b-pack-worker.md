# NR-17/09 작업 12 · 검증 저장 뒤 pack 작업자

기준 `f019ae1bf68b58202f5148143a4c3c5bd549d776`. 제품의 기존 `WorkspaceHistory::record_verified`가 검증된 저장의 Git 기록을 완료하면 `document-history-gix` 작업자에 후속 요청을 전달한다. 기존 승인, 영구 ID 및 저장 결과 분기는 그대로 유지한다.

프로세스당 작업자 하나, 대기 최대 32개다. 같은 프로필·업무·문서·형식의 대기 요청은 최근 버전 이름으로 병합한다. 작업자는 검증된 업무 범위의 저장소를 별도 핸들로 열고 요청에 들어 있는 정확한 버전 하나를 pack한다. 저장할 때마다 이전 버전 전체를 다시 pack하는 비용을 피한다. 이전 버전과 큐 한도를 넘긴 요청의 loose 이력은 읽을 수 있다. 실행 중 들어온 새 저장은 같은 키를 다시 대기시킬 수 있다.

pack 성공을 기다리는 단계는 저장 호출 및 프로세스 종료에 없다. 작업자가 저장소를 열지 못하거나 pack에 실패해도 성공한 저장 콜백에는 그 오류를 반환하지 않는다. 큐는 메모리에 있고 프로세스 종료를 넘겨 복구하지 않는다. loose 객체 및 버전 참조는 보존한다.

실제 Windows 파일 저장 구현을 포함하는 `native-storage-tests`의 합성 HWP/HWPX 회귀에서 pack 잠금을 잡은 채 `FileBinding::save_with_history`와 제품과 같은 Git 기록·예약 포트를 호출했다. 영수증과 원본 바이트를 받았을 때 게시된 인덱스는 0개였다. 잠금 해제 뒤 정상 업무에서 양형식의 인덱스 2개가 게시됐고, 별도 핸들로 열어 양형식 바이트를 비교했다. 다른 업무의 pack 경로를 차단한 뒤에도 작업자가 뒤따른 정상 작업을 처리했고, 장애물 제거 후 양형식의 기존 이력이 그대로 재열렸다. 기존 pack 전용 복사본 재열기 시험과 큐 한도·최신 요청 병합 시험도 통과했다.

```powershell
cargo test --manifest-path apps/editor/native-storage-tests/Cargo.toml --offline --locked -j 2 history_binding:: -- --test-threads=1
cargo test --manifest-path apps/editor-native/document-history-gix/Cargo.toml --offline --locked -j 2 -- --test-threads=1
```

Windows GNU Rust 1.93.1, 전용 오프라인 캐시와 합성 프로필, 두 명령 종료 0. 저장 표적 3건과 이력 8건 통과, 이력 기본 제외 2건 및 별도 읽기 자식 1건 통과. 정규 앱 전체 링크·창 검증 및 종료 도중 강제 중단 시험은 수행하지 않았다. 로그는 `build/nr17-pack/worker-storage-test.log` SHA-256 `8dcf21bfdd3c4aed8085b3d7f2a5620799c85d97933233d12f1c9307ded1208b`, `worker-test.log` SHA-256 `c0c40a63a23df6d296b5aedfa0d44cbdfb8433181fc2b2362f74238828b39e48`이다.
