# NR-18 R14 · 구형 반복 치환 정의 호환

기준은 `ad0da2bb`다. `MacroStore::preview_definition_export`는 사용자가 지정한 절대 `.json` 경로에서 네이티브 v1 업무별 반복 치환 정의 스냅샷을 읽고 정의 이름과 SHA-256을 반환한다. 미리 보기에 대상 저장소나 자격증명이 필요하지 않으며 매크로를 실행하지 않는다.

`import_definition_export`는 승인된 업무와 SHA-256을 다시 확인한다. 기존 정의 스냅샷이 없는 동일 업무에만 잠금 및 원자적 게시를 사용해 저장한다. 다른 업무, 미지원 스키마, 손상된 정의, 미리 보기 후 바뀐 원본, 기존 대상은 거절한다. 원본은 읽기 전용으로 연다. 기록형 매크로, 구형 브라우저 데이터베이스 및 자격증명 이전은 별도다.

합성 프로필에서 다른 업무의 매크로, 업무 스냅샷, 시작 보기 설정 및 익스포트 원본의 바이트 보존을 비교한다. 업무·보기 검사와 양형식 문서 회귀는 별도 테스트 명령으로 실행한다.

Windows GNU 대상에서 `cargo test --offline --locked --lib -- macro_store:: view_preferences::tests workspaces::store::tests`가 28건 통과했다. `cargo test --offline --locked --test native_workspace_import --test native_file_flow`는 5건 통과했다. HWP·HWPX 저장·재열기와 구형 업무 CLI를 포함한다. 로컬 로그는 `build/rhwp-wrap/nr18-r14-store.log`와 `build/rhwp-wrap/nr18-r14-formats.log`에 있다.

`fce6b202` 기준으로 업무의 저장된 반복 치환 목록에 **이전 정의 가져오기**를 추가했다. JSON 선택 후 이름과 개수를 미리 보여 주며 취소가 기본이다. 확인 시 같은 업무의 리비전을 다시 검사하고 승인한 파일만 가져온다.

`native_macro_v1_preview_cancel_approve_and_reopen_both_formats`는 임시 프로필에서 실제 목록·파일 선택기·미리 보기를 조작했다. HWP·HWPX 각각 취소, 승인, 창을 닫고 새 창에서 같은 문서를 재열기, 기존 대상 거절을 확인했다. 다른 업무 정의와 문서·익스포트 원본 바이트가 보존됐다. 로그는 `build/rhwp-wrap/nr18-r14-macro-win32.log`에 있다. 양형식이 포함된 기존 보기 백업 검사도 통과했다.

`f2aabe7b`의 혼합 재시작 회귀는 같은 임시 프로필에서 업무 CLI 가져오기, 업무별 매크로 가져오기, 시작 보기 가져오기를 진행한다. 지원 범위를 벗어난 세 버전과 기존 업무 대상 덮어쓰기를 거절한 뒤 모듈 파일과 합성 익스포트의 바이트를 대조한다. 새 테스트 프로세스가 실제 HWP·HWPX를 다시 열어 활성 업무와 채팅, 업무별 정의, 시작 보기, 문서별 역방향 선택 및 다른 업무의 선택 격리를 검사한다.

Windows GNU에서 `cargo test --offline --locked --test native_workspace_import` 4건이 통과했다. 로그는 `build/rhwp-wrap/nr18-r14-mixed-restart.log`에 있다. 실사용 프로필과 자격증명 이전은 이 로컬 마감 범위 밖이다.

## 명명된 필드를 요구하는 v1 매크로 내보내기

기준 `027363e845ceb965328bae931298ebaabd658e34`. 업무·채팅 어댑터는 배열로 인코딩된 레코드를 이미 거절한다. 구형 매크로 정의의 Serde 역직렬화에는 객체 외에 위치 배열을 받는 경로가 있었다. 따라서 이름이 같은 정의의 올바른 v1 객체를 위치 배열로 바꾼 입력도 비어 있는 업무 정의 슬롯에 게시 가능한 미리 보기로 취급될 수 있었다. 현재 업무 스냅샷과 기존 정의 파일을 덮는 경로는 소스 검토에서 확인되지 않았다.

매크로 가져오기 어댑터가 `definitions` 내부에 명명된 필드를 가진 객체만 허용한다. 기존 버전·업무·중복 필드 검사는 원본 바이트로 실행한다. 추가한 회귀는 잘못된 배열의 미리 보기·가져오기 거절, 원본 바이트, 대상과 잠금 미생성을 확인한 뒤 정상 승인·재가져오기 거절 및 이웃 업무·보기 파일 보존을 검사한다.

이번 차수에는 소스 검토, `git diff --check`, 기존 `scripts/Test-NativeWorkspaceExport.ps1` 구문 검사만 실행했다. Cargo와 신규 링크가 가능한 순번에 고정 오프라인 환경에서 아래 순서로 실행한다. 두 표적 모두 합성 프로필을 사용한다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib legacy_definition_preview_is_read_only_and_import_is_workspace_scoped
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_workspace_import
```

후속 실행은 소스 커밋 `aefa10922a5e40c8a9efa4401853e46df987d8c5`에서 진행했다. 다른 Rust 빌드·링크 프로세스가 없는 것을 확인하고 고정 엔진 `2d33cc40da36477e`의 Windows GNU 오프라인 캐시로 소형 하니스만 링크했다. 현재 매크로 정의 저장소·디렉터리 안전 검사와 추가한 테스트 본문을 사용하고, 테스트 범위 밖의 기록형 매크로와 연결 폴더 테스트는 하니스에서 제외했다. 업무 및 보기 테스트 데이터 생성에는 캐시된 제품 라이브러리를 사용했다.

`macro_store::tests::legacy_definition_preview_is_read_only_and_import_is_workspace_scoped --nocapture --test-threads=1`은 1건 통과, 실패 0건, 0.14초였다. 위치 배열의 미리 보기·가져오기 거절 및 대상·잠금 파일 미생성, 정상 객체 가져오기와 재가져오기 거절, 현재 정의·이웃 업무 정의·업무 스냅샷·보기 설정·JSON 원본의 바이트 보존을 확인했다. 재현 스크립트와 로그는 작업트리의 `build/rhwp-wrap/r14-import-aefa10922/run.ps1`과 `run.log`에 있다. 전체 라이브러리·GUI 링크 및 별도 `native_workspace_import` 실행은 이번 후속 범위 밖이다.
