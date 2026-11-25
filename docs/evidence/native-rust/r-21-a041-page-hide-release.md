# NR-21 A041 현재 쪽 감추기 OpenAI 제안

기준은 `14879ccd5e0ec17b715abb6517902611703cfb48`이다. 정규 AI 메뉴의 1650이 현재 HWPX 쪽의 감추기 제안을 시작한다. 기존 수동 쪽 감추기 메뉴와 A008/A050 경로를 유지한다.

앱은 대화창을 열기 전에 편집기 소유권, 탭, 문서 버전, 화면 쪽 및 해당 쪽의 원래 여섯 플래그를 확보한다. 사용자가 입력한 목표 플래그도 앱에 남는다. N045 전송 확인과 기관 정책을 통과한 요청에는 고정 문구와 `set_page_hide`의 정수 슬롯 0 스키마만 들어간다. 응답은 현재 대상과 버전을 다시 확인한 후 별도의 편집 비교창을 연다. 최종 적용 전에 대상을 또 확인하고 HWPX 사본을 저장해 재열어 조판과 플래그를 대조한다. 기존 쪽 편집 포트에서 한 번의 변경으로 적용한다.

## 재현

동일 Windows GNU 도구와 오프라인 Cargo 캐시를 사용한다. `build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json`의 소스 ID `14adbbf83c779371`과 작업트리의 255개 패치 SHA-256을 대조한다. 환경·프로필·로그는 이 작업트리의 무시 경로 `build/rhwp-wrap/a041-release`에 둔다.

- 일반 확인은 `cargo check --release --locked --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native`로 실행한다. 같은 옵션에서 `--test native_r10_context_boundary`로 R10 통합 시험을 컴파일한다.
- 같은 타깃에서 `cargo test --release --locked --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run`으로 표적 실행 파일을 준비한다. 로그에서 해당 실행 파일을 골라 아래 필터를 각각 `--include-ignored --nocapture --test-threads=1`로 실행한다.
- `native_openai_a041_release_menu`는 실제 메뉴/WinHTTP, 합성 localhost와 HWPX 3쪽 문서를 사용한다. 기관 정책과 사용자 전송 취소, HWP 거절, 탭/편집 리비전 변화, 위조 인수 및 중복 호출, 편집 승인 취소, 적용·사본 재열기·이웃 쪽·원본 바이트·한 Undo를 확인한다.
- 회귀 필터는 `native_page_hide_menu_uses_current_hwpx_page`, `win32_menu_ids_match_only_genuine_menu_commands`, `native_institution_policy_guards_model_menu_dispatch`, `native_openai_replace_primary_release_menu`, `native_openai_a009_release_menu`, `native_next_paragraph_style_enter_and_history_roundtrip`이다.

## 실행 결과

- 공식 엔진 패치 SHA-256 255/255 일치 (`engine.log`).
- 일반 릴리스 `--bin` 체크·링크 및 R10 49/49 통과 (`bin-check.log`, `r10-check.log`, `r10.log`). R10 실행은 위와 같은 타깃·오프라인 옵션에서 `cargo test --test native_r10_context_boundary -- --test-threads=1`을 사용했다.
- 격리 Win32 표적 7/7 통과. 실행 파일 `jueony_editor_native-5569a73e54b6d10b.exe`의 SHA-256은 `ea9ab76690681667ec919c8fd62f30f51726d1c7a91146a58128d7acf6ca14ad`이다. `win32-build.log`, `win32-exe.log`, 각 필터명 로그에서 결과를 확인할 수 있다.

실제 OpenAI 네트워크·키·사용자 문서 및 복합/HWP 쪽 감추기 적용은 범위 밖이다.

## a3f2de1a 통합 후보

기준은 `a3f2de1a0373295c23726eb32a7b238c345e83f3`, 이식 원본은 `79510b6eec4d9f2b204be1e10681c5710c2d220c`이다. `openai_bookmark.rs`, `model_session.rs`, `window.rs`, `window_agent_bookmark_test.rs`의 충돌에서는 기준의 생성·동의·확인·적용·테스트 등록을 유지하고 A041 경로만 추가했다. 기존 메뉴 ID 129개를 대조했고 신규 ID는 A041 1650 하나다. A037 1651, A008 1648, A023 1647, A050 1649, G086 1702와 매크로·인쇄 등록 및 구현을 보존했다.

동일 공식 엔진의 패치 해시 255/255를 대조했다. 위와 같은 오프라인 Windows 옵션으로 `cargo check --bin jueony-editor-native --test native_r10_context_boundary`를 실행해 두 타깃을 확인했다. R10 전체 실행 49건은 앞 절의 원래 후보 검증이며, 이번 통합 후보에서는 타입 검사 범위다. 통합 후보의 실행 로그는 `build/rhwp-wrap/a041-a3f2de1a`에 있다.

통합 실행 파일 SHA-256은 `87a6287f823102d4c08e6f1c2282d64f51127ee2b756bc19c2345f45b77de9a0`이다. 가용 4,528,280 KiB에서 빌드를 시작했다. A041 실제 Win32 및 수동 경로, 메뉴 ID, A008/A023/A037/A050, G086 제한 호출, 매크로 두 표적 및 인쇄 워커까지 12개 필터가 통과했다. A041은 HWP 거절, HWPX 별도 동의·취소·오래된 대상·위조·중복 응답·적용과 사본 재열기 및 Undo를 검증했다. 매크로 가져오기 승인 표적은 첫 실행에서 `REVIEWED.get()` 단언에 실패했고 단독 재실행에서 통과했다. 인쇄는 워커 범위만 실행했다. 물리 프린터와 실제 외부 OpenAI 요청은 미실행이다.

## d31badc1 통합 후보

기준은 `d31badc1dc4b18756b04ff208b30105a89ffd842`, 이식 원본은 `306bc9d90aa2be29e586ee6c74334e156e0c9682`이다. `window.rs`의 명령 분류 두 곳과 고정 전송 문구 검사 한 곳에서 기준의 빈 행·열 삭제 분기를 유지하며 A041을 추가했다. 기존 메뉴 ID 130개와 인쇄·매크로·G086·A050 등록을 기준과 대조했다. A041 1650만 추가됐고 A037 1651과 A038 1652를 유지했다.

준비 엔진 `14adbbf83c779371` 및 패치 해시 255/255를 확인했다. 동일 오프라인 캐시·프로필에서 일반 `--bin`과 R10 통합 시험 타깃의 `cargo check --release --locked --offline`를 통과했다. R10은 타입 검사 범위다. 기존 로그 디렉터리 `build/rhwp-wrap/a041-a3f2de1a`에서 `d31badc1-*` 로그를 확인할 수 있다.

격리 Win32 실행 파일 SHA-256 faecc05e65448165a9cc10cdc1f50a6c8176fba02d6c40df928f099be0cb7c5d. 가용 5,740,020 KiB에서 빌드를 시작했다. 표적 5/5 통과. A041 정규 메뉴의 HWP 거절, HWPX 동의·취소·위조 응답·대상 변경 거절, 사본 재열기·원본 바이트·한 Undo와 수동 메뉴를 확인했다. 메뉴 ID 왕복, A037 빈 행 삭제 및 A038 빈 열 삭제 표적도 통과했다. 이 기준에서 A050·인쇄·매크로·G086은 소스와 등록 대조 범위이며, 해당 표적 실행 결과는 위의 a3f2de1a 절에 있다.
