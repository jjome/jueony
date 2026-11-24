# 네이티브 입력·PNG 배경·필드 변환·책갈피 시험 메뉴 통합

기준은 `4073b021`, 검증 제품은 `84f797537481032b0432a278c228e2a0b3f0efe4`다. 요청 입력 키 `8be9b33e`, PNG 구역 배경 `1bb5abca`, 필드 손실 거절 `32fcf90b`, 시험 빌드 책갈피 메뉴 `67b57eb7`를 결합했다. 부분 구역 용지 1590, PNG 배경 1591, 문단 번호 1595, 표 열 균등 1596을 확인했다. 겹친 책갈피 테스트 파일은 기존 내부 호출 검사를 보존하고 새 메뉴 검사를 별도 모듈에 두었다. 메뉴 ID 900의 존재와 디스패치 여부를 기본 및 시험 설정에서 각각 단언한다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`과 로컬 오프라인 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --release --all-targets --no-fail-fast --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

기능을 켠 앱 테스트 바이너리에서 필터별 비활성 데스크톱과 임시 프로필을 사용했다. 각 필터에 `--nocapture --test-threads=1`을 주고, 기본 제외 테스트에는 `--ignored`를 추가했다. PDF에는 해시를 확인한 기존 Poppler 26.07.0(`1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`) 절대 경로와 런타임 DLL 경로, 이전 합성 `hwpx-1-2.pdf`를 전달했다.

일반 릴리스 및 기능 플래그 테스트 바이너리 빌드는 종료 코드 0이었다. 격리 표적은 39개 필터에서 52건이 통과했다. PNG 검사 두 개를 처음 한 프로세스에 묶었을 때 파일 선택 검사는 통과했고 렌더 검사 종료에서 `CloseDesktop`이 실패했다. 같은 바이너리에서 두 검사를 프로세스별로 분리해 모두 통과했다.

전체 오프라인 Cargo는 종료 코드 0이었다. 상위 타깃 56개에서 415건 통과, 0건 실패, 28건 기본 제외였다. 자식 프로세스의 출력은 상위 시험 집계에 중복 합산하지 않았다.

| 검사 | 검증 범위 |
| --- | --- |
| `native_model_prompt_enter_reviews_multiline_before_transfer` | Enter 전송 확인, Shift+Enter 줄바꿈, 합성 조합 메시지, 취소 시 연결 없음, 명시 승인 뒤 두 줄 송신 및 503 |
| `native_openai_bookmark_menu_prototype`, `native_openai_bookmark_loopback_approval`, `native_agent_point_bookmark_approval` | 시험 메뉴와 기존 내부 호출, 합성 OpenAI, N045·취소·오래된 문서/위치 거절 및 양형식 사본·Undo |
| `native_first_page_png_background_approval_repaints_and_reopens`, `native_background_png_picker_selects_and_cancels_on_private_desktop` | 양형식 로컬 PNG 선택·승인·렌더·재열기와 취소, 원본 및 기존 구역 보존 |
| `native_pdf_chat_model_dispatch`, 혼합 판본·연결 자료 갱신, 질문 검색, 기존 자료 승인 | 실제 합성 PDF/Office와 승인 데이터, 원본 갱신, 기존 N045·자료 동작 |
| `edited_public_corpus_preserves_or_refuses_cross_format_saves` | 고정 해시의 공개 문서 합성 편집본을 읽어 작업 복사본에서 변환. 두 허용과 메모·누름틀 손실 두 거절, 기존 대상 및 원본 보호 |
| `approved_readonly_pdf_import_preserves_source_and_occupied_target` | 기존 합성 PDF의 CLI 승인 가져오기와 원본·대상 보존 |

책갈피 메뉴는 `cfg(test)`와 두 시험 기능 플래그의 조합에서만 등록된다. 기본 메뉴 검사는 기능 플래그를 켠 앱 시험과 기본 릴리스 시험에서 각각 실행했다. 실제 계정·기관·외부 모델과 물리 한국어 IME는 실행 범위에서 제외했다.

실제 기본 제품 `jueony-editor-native.exe`의 SHA-256은 `eef6447bb1f4fe054e68d04feedabb5436ca71db1bbcfbb599e4edc819d436aa`다. 그 바이너리의 UTF-16 데이터에서 일반 OpenAI 요청 문구를 확인했고 시험 메뉴 문구는 없었다. 같은 소스의 기능 플래그 시험 바이너리에는 시험 메뉴 문구가 있었다.

기본 릴리스 Cargo에 기록된 `native_public_conversion` 실행 파일에는 `JUEONY_N002_CORPUS`로 기존 `build/tenth-public-corpus-complete-236`을 지정하고 `--ignored --nocapture --test-threads=1`을 전달했다. 공개 문서 기반 편집본의 고정 SHA-256을 검사한 뒤 격리 임시 복사본만 사용했다. 필드 손실 두 건을 `ContentLoss`로 거절했으며 두 허용 건의 입력·출력 페이지 지문과 CLI·도메인 결과가 일치했다. `jueony-doc` 테스트 실행 파일에는 `JUEONY_IMPORT_TEST_PDF`로 합성 PDF를 지정하고 `--ignored --nocapture --test-threads=1 approved_readonly_pdf_import_preserves_source_and_occupied_target`을 전달했다. 두 실행 모두 종료 코드 0이었다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `integration-2109-release.log` | `8d1886774074fc6900b59ef5aeba583b58e863eb8f7185277d73384d800a72b9` |
| `integration-2109-featured.log` | `7d6a3c82c283934c47191c28fa2ac60dee1aeb32521460a60c0c4870edf74199` |
| `integration-2109-win32-status.log` | `b6c4c46b804e2af404dabe4ce36543db117526db13ef95f0cf66a949dfc67f81` |
| `integration-2109-png-retry-win32-status.log` | `a229862f01e98b824e271505f7d6f434fd348ddcbfb84d76d110bd54fd845efa` |
| `integration-2109-menu-pe-final.log` | `91e7d93e5da8f80e2f3398435b25d4e6fa716bb86372c9d26d508112501fef33` |
| `integration-2109-default-menu.log` | `3c8b01b4c7821a92deced68079f035dfa04c2d2fcd493637919325da6b69145c` |
| `integration-2109-conversion.log` | `0a70cb64399711361e1f613d4440bb52ead3869f9c84cfb985499adcf2b84e02` |
| `integration-2109-pdf-cli.log` | `5ceec8a7285b513f34db6e80f7a07d34065f85a53e0d17d9c254faeaed6e2f78` |
| `integration-2109-cargo-all.log` | `a348c3c6daa48945be56c448232e84c3d4551c0a899942b53f16174d0baf758e` |
