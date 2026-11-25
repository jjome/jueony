# NR-22 N035 연결 자료 두 파일의 수동 작업자 검색

기준은 `80f171fc785d5f391187e696208f956fd495cf9d`이다. 연결 자료 선택 창에서 현재 업무의 같은 연결 폴더 아래 HWP/HWPX 파일 두 개를 명시 선택하면 기존 수동 검색 작업자를 사용한다. 검색은 UI가 넘긴 선택 순서를 유지한다. 내용과 파일 ID가 모두 같으면 기존 색인과 인용 세대를 재사용하고, 내용이 같아도 파일 ID가 바뀌면 기존 인용을 만료시킨다.

원본을 확인할 수 없는 파일은 결과에서 제외한다. 읽기와 게시 직전 검증 사이에 한 파일이 바뀌면 해당 파일의 인용만 철회한 뒤 나머지 색인에서 순위를 다시 계산한다. 결과에 포함될 수 있는 각 원본은 기존 Windows 읽기 전용 핸들로 게시까지 고정한다. 승인·파일 ID·SHA 재확인은 기존 인용 흐름을 사용한다.

원본 한 파일당 기존 32 MiB 제한, 두 자료의 합산 색인 텍스트 16 MiB와 32,768블록, 최대 결과 64건을 유지한다. 자료 세 개 이상은 기존 수동 경로를 쓴다. 자동 갱신은 이전과 같이 한 파일에만 적용된다.

고정 256패치 엔진 `2d33cc40da36477e`와 Windows GNU에서 재현한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_ -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes -- --test-threads=1 --nocapture
```

두 파일 작업자 사례는 HWP/HWPX의 선택 순서, 두 핸들의 공유 제한, 동일 바이트 교체, 안정적 이웃 인용 재사용, 파일별 누락·잠금, 게시 전 교체 및 이전 세대 거절을 검사한다. Win32 대화상자 사례는 지연 중 검색어 변경과 창 파괴에서 두 파일 검색 결과가 게시되지 않는지 검사한다.

기존 `package-27e4b1bc` 256패치 캐시와 Rust 1.93.1을 사용했다. 가용 물리 메모리 4,946,456 KiB에서 표적 하니스만 링크했다. `build/n035-two/two-tests.exe linked_ approved_workspace_source_is_rechecked_for_external_changes --test-threads=1 --nocapture` 결과는 17건 성공, 0건 실패, 16건 필터링, 2.14초였다. `build/n035-two/test.log`에 저장했다. 전체 앱 빌드와 대형 자료 성능 계측은 하지 않았다.
