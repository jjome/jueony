# NR-22 N035 단일 연결 자료 자동 갱신

기준은 `f2e8e6d9dbdd81259ceb7ce333f8d41419aa8f0a`이다. 현재 업무의 연결 자료 창에서 HWP/HWPX 한 파일을 선택하고 수동 검색에 성공한 뒤에만 5초 타이머가 작동한다. 타이머는 확인 작업을 예약한다. 파일 열기, SHA-256, 색인 및 검색은 작업 스레드에서 수행한다.

진행 중인 작업은 하나이며 반복 타이머 이벤트는 최대 한 건의 후속 확인으로 합친다. 같은 파일 ID와 SHA이면 기존 색인과 결과를 유지한다. 변경 또는 읽기 실패를 관측하면 이전 목록과 미리보기를 비운다. 일치하는 새 스탬프를 두 번 연속 관측하면 기존 검색 작업자로 다시 검색한다. 작업자는 추출 전 스탬프를 대조하고 게시 직전 파일 ID와 SHA를 다시 확인한다. 읽기 전용 원본 핸들은 최종 대조부터 게시까지 유지된다. 동일 바이트의 새 파일 ID는 색인 텍스트를 재사용하면서 이전 세대의 인용을 만료시킨다.

프로필 개정·업무·채팅·연결 권한은 기존 범위 검사에 따른다. 검색어 입력 변경은 이전 세대를 무효화하고 주기 확인을 정지한다. 다른 수동 검색 요청이 들어오면 최신 요청 한 건만 남긴다. 창이 닫히면 작업 결과 채널이 폐기된다. 이미 진행 중인 OS 파일 읽기는 취소가 끝날 때까지 완료될 수 있다. 다중 자료, 영속 본문, 디렉터리 스캔 및 외부 요청은 이 경로에서 사용하지 않는다.

Windows GNU 및 고정 엔진 `2d33cc40da36477e`(256패치)에서 다음 표적을 직렬로 실행할 수 있다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_ -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes -- --test-threads=1 --nocapture
```

Win32 대화상자 하니스는 합성 `WM_TIMER` 메시지로 안정화 및 작업 합치기를 재현한다. 단일 HWPX에서 다른 내용과 동일 바이트의 다른 파일이 연이어 나타날 때 중간 판본은 게시되지 않아야 한다. 업무 변경과 지연된 검색 중 입력 변경·창 파괴도 관측한다. 기존 합성 원본·승인 표적은 폴더 철회, 파일 교체, 잠금 및 이전 인용 거절을 함께 검증한다.

기존 `package-27e4b1bc` 256패치 캐시와 기준의 로컬 라이브러리 및 래퍼를 재사용했다. 링크 전 가용 물리 메모리 3,938,736 KiB에서 Rust 1.93.1로 표적 하니스만 링크했다. `build/n035-auto/auto-tests.exe linked_ approved_workspace_source_is_rechecked_for_external_changes --test-threads=1 --nocapture` 결과는 15건 성공, 0건 실패, 16건 필터링, 27.27초였다. 로그는 `build/n035-auto/test.log`에 있다. 전체 앱 빌드 및 대용량 문서에서의 폴링 비용 계측은 수행하지 않았다.
