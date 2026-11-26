# NR-26 36차 Windows 통합 검수

기준 `cb53826188bd14ac020b1745167634f6f68eedb8` 위에 N005 `e1754436e 5ec0b6e1`, G038 `5e49ed032 d4b30fc86 7982483d`, R07 `b51ce6678`, R05 `08b8cfcec 18b216273 c8a8aa3a 6d81d035`를 순서대로 충돌 없이 적용했다. 소스 `2a3d582a60739a9db09210e81f380281987cad02`, 트리 `9bf417c3f332b50749576aada5c170c589141cca`, 아카이브 SHA-256 `1c7ec2110889e21d18768cf691321ef9ad70d1dd052db861d33034cb35115883`. 메뉴 enum 295개, 중복 0. 공식 257 엔진 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`.

G038 읽기 전용 합성 파일 SHA-256은 HWP `9d4a8012d257bff019e964002be56a82b982ed6158f49eb8de7daa6112e9f375`, HWPX `7fb7a54e077027fe1e034703c6e702576e1bb9e565d16658fc43f1dd8959b830`이다. 기존 본문·머리말·각주·중첩 시료 8개와 함께 36차의 별도 전후 영수증에 저장했다. R07은 증명한 로컬 `pdftotext.exe` SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`만 사용한다. 35차 통과·실패 기록을 포함한 1642개 비교 대상 중 공식 ZIP 두 개의 SHA-256은 105823e5 `d77abd9048d39efe46e035adc57545f73f49930890ca939c0d30d6a671eb871d`, ddb5a56d `eb02fcbb29ab9e00e98a7bfe98932e5f73c384aef3fc347022b8de025ed82368`이다.

명령은 `build/nr26/batch36/run-core.ps1 -IsolatedSlotConfirmed`와 `run-file.ps1`이다. Windows GNU `--release --locked --offline --jobs 1`, 앱은 `native-isolated-desktop-tests,model-loopback-tests`, 외부 파일·라이브러리는 기본 feature다. `native_file_flow.rs`에 파일 전체를 제한하는 cfg는 없고, Word/PDF는 실제 라이브러리 등록명을 사용한다. PDF만 별도 기본 제외 해제를 사용한다. 각 표적은 EXE의 `--list`를 바탕으로 폐기 프로세스에서 한 건씩 실행한다. R12 후속, 실계정, 한글 2024, 운영 설치와 물리 장치는 이번 실행 범위 밖이다.

## 실행 결과

Windows GNU 일반·격리 타입과 격리 앱 단일 링크 종료 0. 앱 `--list`에서 확정한 12건 중 9건 통과, 3건 실패(101). 정확 표적은 각각 별도 폐기 프로필과 `--exact --include-ignored --test-threads=1 --nocapture`로 실행했다.

| 표적 | 결과 |
| --- | --- |
| R05 보호 사본 편집 HWP/HWPX 및 기존 첫·선택 보호 쪽 양형식 | 6/6 통과 |
| N005 HWP 4×2 및 3×3 | 2/2 통과 |
| N005 HWPX 4×2 | 실패. `chat_model_win32_test.rs:182`에서 선택 관측값 None, 기대 `gpt-4.1-mini`. 실제 분할에 도달했다는 증거 없음 |
| G038 기존 본문 | 통과 |
| G038 직속 머리말 HWP/HWPX | 2건 실패. `window_body_style.rs:2619`의 본문 이웃 `paragraph_style(saved, body)`가 양형식 모두 Ok(22) 대신 Err(Unsupported). 뒤의 머리말 정렬·본문·레이아웃 단언은 미검증 |

기본 feature에서 R05 `native_file_flow` 정확 1건, R07 Word·PDF 라이브러리 정확 2건이 각각 종료 0 및 1 passed였다. 라이브러리 빌드 후 실행기에서 모듈명 `::`을 폐기 폴더 이름에 넣어 중단되어, 같은 EXE를 지문으로 확인하고 짧은 폐기 폴더 이름으로 재사용했다. PDF의 기본 제외 상태를 목록에서 확인했으며 `r07-pdf-explicit.log`만 실제 실행으로 집계했다. 검증된 로컬 Poppler의 지문도 실행 전후 일치했다.

35차·두 ZIP을 포함한 1642개 경로/지문 전후 차이 0, 36차 시료 10개 차이 0이다. 아래 경로는 `build/nr26/batch36` 기준이다.

| 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 0f7aeb8157d3c91139999f180eca0c35cf415c576b38452bc2f82e2994a7989f |
| optional-protected-file.exe | ea6413c1e3581c9b537853b01283ef25f6baed7c67db9fff51734efab2e043e6 |
| optional-citation-lib.exe | fa2c6aca21dab8bbc7954635080446f3700a790496ca75c3c26f28b932451b53 |
| r07-pdf-explicit.log | 7b8131f3936ef3c27811548323ecdf74d4edd4567e2e8910e815a22eb62a2a7d |
| approved-hwnd/native_openai_n005_hwpx_4x2.stderr.log | c29fdd5b4083b1e18e79bf5cbb01d1228d09207ff7741251f2e7a10011d0ede9 |
| approved-hwnd/g038_native_direct_header_style_order_hwp.stderr.log | 52ad0fbbe706882cdb8760db5b42b6e358b9fcda76da94ddf934c58ec400a3d9 |
| approved-hwnd/g038_native_direct_header_style_order_hwpx.stderr.log | 5c4b341a1d1139456a7a82e19d2395ac252d75b6570c18ee4844db674140bd98 |
