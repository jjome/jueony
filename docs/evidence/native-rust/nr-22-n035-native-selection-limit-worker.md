# NR-22 N035 네이티브 참고 자료 선택 상한 내 수동 작업자 검색

기준은 `9616a81d6db9d867d3b1c3e39d112c979d71f449`이다. 현재 업무에 연결된 한 폴더에서 명시 선택한 HWP/HWPX 파일의 수동 검색은 기존 선택 상한 64개까지 작업 스레드에서 수행한다. 네이티브 검색 진입에서 UI 스레드 읽기·추출 콜백을 제거했다. 기존 임시 및 Office 자료 경로를 사용하며, 자동 갱신은 네이티브 파일 한 개에만 적용된다.

기존 파일당 32 MiB, 합계 색인 16 MiB와 32,768블록, 최대 결과 64건을 유지한다. 읽을 수 없거나 게시 직전 ID·SHA 대조에 실패한 자료는 해당 파일만 철회한다. 작업자가 선택 순서를 유지하고, 파일 상태가 동일하면 이전 추출문을 재사용한다. 게시할 각 원본에 대한 읽기 전용 핸들은 UI 게시까지만 유지한다.

고정 256패치 엔진 `2d33cc40da36477e` 및 Windows GNU에서 재현한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_ -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes -- --test-threads=1 --nocapture
```

세 파일 Win32 대화상자 사례는 HWP/HWPX 혼합, 파일명 역순, 중간 파일 누락 후 나머지 결과 순서, 지연 중 새 입력 및 창 파괴 시 미게시를 검사한다. 두 파일 및 기존 업무·인용 회귀도 함께 사용한다. 선택 상한에서의 전체 처리량과 최대 파일 크기 조합은 별도 계측이 필요하다.

기존 `package-27e4b1bc`의 256패치 엔진을 재사용했다. Rust 1.93.1로 기준 래퍼, 로컬 라이브러리, 표적 하니스만 빌드했다. 마지막 링크 전 가용 물리 메모리는 6,196,232 KiB였다. `build/n035-limit/limit-tests.exe linked_ approved_workspace_source_is_rechecked_for_external_changes --test-threads=1 --nocapture`는 18건 성공, 0건 실패, 16건 필터링, 2.14초였다. 출력은 `build/n035-limit/test.log`에 있다.
