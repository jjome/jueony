# b3d52ebc Windows 키트와 격리 표적

제품 `b3d52ebc01b7e73cd47c9a6aec125428bd99981a`, 트리 `8bd1aad62ed5927d7e648974a082ead3e46fd0a7`, ref `codex/jueony-package-b3d52ebc`, tar SHA-256 `a8a2bb408fa5d287c9472f3f11003ad209ce64de60ff9fb51645104c88a44ac6`. 변경 경로 389개를 Git 블롭과 대조했다. 공식 256패치 엔진 `2d33cc40da36477e`, 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

기존 Windows GNU 캐시에서 `--offline --locked --jobs 1`로 릴리스 전체 타깃 체크 1분 09초, 정규 lib/bins 3분 07초 및 새 오프라인 키트 생성 모두 종료 0. 정규 빌드 시작 시 편집기 프로세스는 관측되지 않았다. 기존 키트 및 입력 지문 전후 일치. 캐시 소스 복원. 키트와 원시 로그는 `build/rhwp-wrap/package-b3d52ebc` 아래에 있다.

격리 테스트 앱은 `cargo test --release --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run`을 같은 잠금·오프라인 단일 작업으로 한 번 실행해 6분 28초에 종료 0이었다. 하니스는 캐시의 `target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-8c20d715f82e02ee.exe`, SHA-256 `6fdbc45d291b9f966c55f1036c3d87420bb2854a6d594480e30e4ec3ebebbbbc`이다.

각 필터는 사설 데스크톱과 별도 폐기 프로필에서 `--exact --nocapture --test-threads=1`로 순차 실행했다.

- G061 `original_paper_paste_menu_binds_two_open_tabs` 종료 101. 확인 창 미표시 `window_body_page_text.rs:900` 후 `CloseDesktop` 단언 실패. 로그 `isolated-1.log`.
- N015 `n015_rectangle_pair_ctrl_click_order_reopens_without_single_edit_focus` 종료 0. 격리 하위 시험과 상위 시험 모두 통과. 설치본 최종 게시 결과는 별도 범위. 로그 `isolated-2.log`.
- N006 `n006_equal_words_in_distinct_parents_keep_approval_bound_in_both_formats` 종료 101. `preview/nested_table_read.rs:323`의 `EngineFailure`. 로그 `isolated-3.log`.

전체 기본 스위트는 시작하지 않았다. 설치는 별도 검증이다.

```text
c0a0f7ba6393eb208185a820aa06bc8db212ed1144f8441a40dc2a639e59d215  jueony-editor-native.exe
873600141dfab641befaf3a79f9dd099caf0cd0eaf56e3234fe8d7609803486f  jueony-doc.exe
0d55531bdba90daa3de318464bf652471a73d7e10ea88d1bb5bad0db69ee6185  jueony-workspace.exe
8eea7c85e35784a5a692232da239f7ef7e010bce2ccd0941e893c830cd73b54e  package.json
```
