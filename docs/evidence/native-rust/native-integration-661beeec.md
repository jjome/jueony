# NR-16 통합 검수 · G059 · A016 · G070 · A019

기준은 `3e351ad4`, 제품 커밋은 `661beeecd71166f315b1091f1ff24b0600d980f1`이다. 로컬 `codex/jueony-integration-0049`에 G059 `93f2581f`, 문단 실선 `767bd627`, G070 `4764e4af`, A019 `46aed5be`를 차례로 병합했다. G059가 추가한 편집 포트와 G070의 래퍼 단위 테스트 등록을 유지했다.

관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다. 빌드는 준비 엔진과 기존 Cargo 캐시가 있는 고정 소스 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 했다. 직전 검증 사본 기준 `e10f503c`에서 갱신하는 패치의 역적용 검사에 통과했다. 두 검증 후보 사이에 바뀐 `apps`, `engine`, `fixtures` 경로 45개의 Git 정규화 블롭과 준비 엔진 `51a97fdb577378f1` 매니페스트에 기록된 패치 254개의 SHA-256을 대조해 모두 일치했다. 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다.

## 재현

Windows GNU Rust 1.93.1과 LLVM-MinGW에서 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`을 사용했다. Win32 표적은 비활성 데스크톱에 개별 합성 TEMP·APPDATA·LOCALAPPDATA를 부여해 실행했다.

```powershell
cargo build --release --locked --offline -j 2 --manifest-path apps/editor-native/Cargo.toml
cargo test --release --all-targets --no-fail-fast --locked --offline -j 2 --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test --no-run --locked --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo test --release --locked --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --lib -- terminal_page_owner_tests --nocapture
```

## 일반 릴리스 및 Win32

일반 릴리스가 종료 코드 0으로 빌드됐다. 실행 파일의 SHA-256은 `973f55c360963464ea0ec81e8ca814ace95a050649300e56c2c28a42ad7ffeff`이다. 이 PE의 A018 점 책갈피 제안과 A019 점 책갈피 이름 변경 제안 레이블을 확인했다. 이전 시험 레이블은 PE에 없었고, 메뉴 테스트에서 ID 900의 미등록 및 A019 ID 1610의 매핑을 확인했다.

- A018과 A019의 실제 메뉴를 로컬 합성 `gpt-4.1-mini` 루프백으로 실행했다. A019는 HWP/HWPX 각각 16가지 검사로 타 제공자·모델·범위 선택, 전송 미승인, 정책 오류, 잘못된 응답, 편집 승인 취소 및 오래된 대상 거절과 정상 적용을 확인했다. 정상 적용에서는 같은 형식 사본 검사, 저장 전 원본 보존과 Undo를 확인했다. N045 기관 정책 및 참조 자료 데이터 취급 회귀도 통과했다.
- 양형식 문단 실선 적용·취소·Undo·저장·재열기와 Direct2D 픽셀을 확인했다. 기존 문단 채우기와 이웃 스타일, 선택 상태도 검사했다.
- 미주 선택의 재시작 격리와 미주 모달의 소유 범위·캐럿 복원, 본문/같은 셀 잘라내기, 인라인 PNG 잘라내기, HTML 붙여넣기, 탭 격리가 통과했다.
- G127은 HWP/HWPX A4·Letter 세로·가로 입력을 사용했다. 합성 메모리 GDI 32조합의 역순·홀짝·2쪽/4쪽 슬롯과 실제 Win32 미리보기 8입력의 1쪽·2쪽·4쪽 화면을 확인했다. 첫 실행에서 검수 스크립트가 테스트에서 생성할 디렉터리를 미리 만들어 행렬이 중단됐고, 뒤따른 미리보기도 입력 PDF 부재로 중단됐다. 동일 바이너리에 새 경로를 넘겨 두 표적 모두 종료 코드 0으로 재검증했다.

정상 Win32 표적은 15건이다. 원시 로그는 관리 worktree의 무시 경로 `build/rhwp-wrap/integration-0049-evidence`에 보존했다. 개별 결과는 `integration-0049-win32-status.log`와 `integration-0049-print-retry-win32-status.log`에서 확인할 수 있다.

G059의 앱 방어는 승인 발급 편집기·버전·화면 쪽을 다시 확인한다. 래퍼 방어는 쪽 구조·본문·구역의 사전 지문을 비교하고 적용 시 이웃 문단·리소스·조판의 사후 대조 실패를 체크포인트로 되돌린다. G059 Win32 메뉴와 사용자 승인은 별도 범위다. 실제 계정, 키, 기관망, 사용자 문서/프로필 및 인쇄 장치를 사용하지 않았다.

## 오프라인 Cargo와 저장·변환

- 일반 릴리스 `--all-targets`는 58개 타깃, 통과 435건, 실패 0건, 기본 제외 29건으로 종료 코드 0이다. 타깃마다 최상위 결과만 집계했다.
- G059 도메인 표적은 양형식에서 타 편집기·리비전·쪽 승인 재사용, 첫 쪽·끝 쪽과 구조가 보호된 문서의 삭제를 거절했다. 허용된 중간 쪽은 삭제 후 양쪽 이웃의 모델과 레이아웃, 저장·재열기, 한 번의 Undo/Redo 바이트를 비교했다. G070 저장 표적은 두 형식의 숨김 끝 문단의 쪽 소유권과 저장·재열기·Undo를 확인했다. 두 표적은 전체 실행 후 같은 바이너리에서 각각 다시 실행해 통과했다.
- `native_public_conversion`은 기본 제외 표적을 별도로 실행했다. 해시가 고정된 N002 공개 시험 입력 4개에서 앱 포트와 CLI를 함께 실행해 교차 형식 변환 허용 2건과 `ContentLoss` 거절 2건을 확인했다. 양쪽 모두 원본과 이미 존재하는 대상을 보존했다. 손실 거절 입력의 동일 형식 사본은 원본과 바이트가 일치했다.
- 독립 래퍼 릴리스의 `terminal_page_owner_tests` 2건과 같은 바이너리의 `paragraph_solid` 2건이 통과했다. 숨김/가시 끝 문단의 쪽 소유와 체크포인트 복원, 양형식 실선·채우기의 공유 레코드 보존을 확인했다. G070 합성 대형 표는 기대되는 레이아웃 오버플로 진단을 남겼으며 단언은 통과했다.

전체 결과는 `integration-0049-cargo-all.log`와 `integration-0049-cargo-counts.log`, 토큰 및 저장 표적은 `integration-0049-native_body_page_removal.log`와 `integration-0049-native_multipage_storage.log`, 별도 검사는 `integration-0049-public-conversion.log`, `integration-0049-engine.log`, `integration-0049-engine-border.log`에 있다.
