# NR-26 52차 Windows 검수 준비

실제 로컬 제품 기준 `4c2bb643919e49964e167eacfe76720e2a41cd66`에 `a718b9119 4b93a7dae 3bd54a50c adbaa8b24 1d6b45b4d 95e9b50a1 6f6f00e54 9428c0816 4b64e4abc b4de6cc8e def41e6c3 aaeec3c52 4c1b8fd48 c338c525f 93ca60afe 6a3866566 70a02e820 4041c2354`를 순서대로 적용했다. 충돌은 없었고 18개 stable patch ID가 모두 일치했다. G038/N015/N029의 승인된 제품 변경은 기준에 있다.

고정 소스 `6ece91145e6d8c3d9a01a9508d9845b146e29b63`, 트리 `2663be88cf5908ea7ddb1e41d3c99bcae910a6fe`, 아카이브 SHA-256 `40C03C5EDE0135FAA903FC19409C258CCBE68726388833A5B14C73483795D361`. 원시 준비 경로는 `build/nr26/batch52`이며 `changed-paths.txt`, `patch-ids.json`, `shared-files.patch`에 파일별 차이를 기록했다.

공유 `window.rs`의 52차 diff는 Ctrl+Enter를 가로채 기존 쪽 나누기에 전달하는 동작이다. N015의 그림 Ctrl+클릭 처리에는 변경이 없다. `window_tabs_test.rs`에는 N021 쪽 나누기 및 G111 시작 보기 시험을 추가했으며 N015 그림 쌍·단일 그림 재시작 단언에는 변경이 없다. `window_body_style.rs`에는 N013 시험·갤러리 연결이 추가됐고 G038 중첩 양형식 메뉴 시험은 그대로 등록되어 있다.

`24329a90`의 네 준비 문서에서 등록 후보를 확인했다. 슬롯 이후 일반·격리 전체 타입 검사와 앱 링크 한 번, 격리 앱 정확 23건(N040, B079, G111, N021/B120, G099, 합성 N007, N013, G038, N023, G113, N015 제어), 기본 lib 1건, 기본 `--test n013_style_gallery_preview` 3건 및 공식 257 래퍼 6건(B079와 G113)을 순차 실행한다. 적격 `--list`는 실행 전에 각 바이너리에서 다시 확인한다. `static-test-sources.txt`에 33개 소스 선언이 있고, 준비한 PowerShell 파일의 구문 검사 및 `git diff --check`를 통과했다. 준비 엔진은 기존 `ccf528d99a449241`이다.

51차 중첩 정상·보호 HWP/HWPX 4개를 포함한 시료 경로 56개를 재대조했다. a43c59f9 ZIP SHA-256 `F95A849E1E0729C5C7C768D05665042FCF5223B38ADA51E8ED00E6AE4E9BAE63`, 영수증 SHA-256 `C8FFDBB47A9FD17DA94BC09383EC88ADAF3D01740A0CACD58EA2E1E6AE2349F9`. 51차 실패 N023·G113의 원시 stderr와 최초 타입 오류 로그는 보존 목록에 넣었다. 3,898개 보존 경로 목록 SHA-256은 `5B29682B02A7B8D12CDA14C3461F9EE73810FD730A2196910FE0508CB4A4EE44`다.

공유 슬롯 인계 전이므로 Cargo, 링크, 바이너리 등록 검사 및 HWND는 미실행이다.
