# NR-11 A015 로컬 문단 번호 해제 승인

기준은 `670c664dbbe78719bcd5e4d6d61ee5d6a586b76f`, 구현 및 시험 소스는 `8995bd1d28b6063707541d5da23b72984971076c`이다.

AI 메뉴의 **현재 문단 번호 해제 검토…**(1675)는 현재 본문 문단의 번호 정의 ID와 수준을 기존 로컬 확인창에 표시한다. 일반 본문에 선택 없이 캐럿이 있고 기존 기본 번호 정의가 해석되는 경우를 지원한다. 승인은 같은 문서 인스턴스ㆍ탭ㆍ업무ㆍ리비전ㆍ캐럿에 묶이며 확인된 요청을 한 번만 소비한다. 적용 전에 같은 형식 사본을 저장하고 다시 열어 문단과 번호 정의 참조를 대조한 후 기존 수동 포트의 번호 해제를 호출한다. 글머리표·개요·사용자 지정 번호 정의 해제는 이 진입점의 범위 밖이다.

## 실행 결과

- 공식 준비 엔진 256패치, source ID `2d33cc40da36477e`. 준비 매니페스트 SHA-256 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`. 로컬 패치 256개의 이름과 SHA-256을 매니페스트와 각각 대조했다.
- `cargo check --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/n030-body-list/target --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests` 종료 0. 격리 worktree의 `build/rhwp-wrap/a015-local-670c664d/type.log` SHA-256 `2d6c56211751262cf77618db2f8920de6d0f0dd3179f928563bb92a558700457`.
- 동일 설정에서 `--bin jueony-editor-native --test native_r10_context_boundary`를 기능 플래그 없이 검사하여 종료 0. 동일 폴더의 `regular-r10.log` SHA-256 `9795c2647a9f68c23d05d8818f393d3decdc53c4be83408e1f53fab74faa6ca9`.
- 1673, 1674, 1675 각각 enum 내 단일 ID, AI 하위 메뉴, 숫자 매핑 시험 및 `WM_COMMAND` 분기가 있음을 정적으로 확인했다. `git diff --cached --check` 통과.

## HWP/HWPX 도메인 표적 실행

`native_r10_context_boundary.rs`가 포함하는 실제 `numbering_clear.rs`와 `model_session.rs`를 Rust 1.93.1 및 같은 256패치 Windows GNU 캐시로 직접 링크했다. Cargo 통합 대상 링크가 일반 보조 바이너리도 예약해 취소했고, 캐시에서 갱신된 라이브러리와 호스트·타깃 의존성을 명시해 R10 시험 실행 파일 하나를 생성했다. 정규 패키지는 생성하지 않았다.

- 직접 링크 종료 0. `build/rhwp-wrap/a015-local-670c664d/direct-link-final.log` SHA-256 `5d1560d2273e602e83283c40925fbd89993f5884896dadd8a5b024af2b3e379f`. 같은 폴더 `direct-link-final-args.txt`에 PowerShell `Get-Content`로 읽어 `rustc.exe @argsRust`에 전달할 인수를 기록했다. 인수 파일 SHA-256 `c6c3bb794889960796d5938d3133daa70ca79850d2fd793ff66742bd33bb9369`. 실행 파일 SHA-256 `c44f8d95c6dd048248d88bbdae1cf69c4143b5d1ae8d643c1808abceb7373d35`.
- 격리한 `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`로 `a015-r10.exe agent_review::numbering_clear::synthetic_a015_numbering_clear_requires_single_approval --exact --nocapture --test-threads=1` 실행. 종료 0, 1 passed, 0 failed, 61 filtered out, 시험 1.23초. 같은 폴더 `runtime.log` SHA-256 `60523e8a3b112ede0b2824431b866fe5e9f7d32d09f946925ef4f1a4502ca14f`.
- 두 형식 각각에서 취소한 승인은 소비할 수 없었고 다른 탭·캐럿과 오래된 리비전을 거절했다. 승인한 요청은 한 번 소비됐고, 분리 사본으로 적용을 검증한 뒤 실제 문서 리비전이 한 단계 증가했다. 같은 형식의 사본을 재열어 대상의 번호 해제, 이웃의 동일 정의 참조, 번호 정의 수와 대상 정렬·텍스트를 확인했다. 한 번의 Undo로 기준 상태가 복구됐고 원본 파일 바이트는 일치했다.

일반 Win32 메뉴의 실제 확인창·포커스 경로와 운영 공급자는 실행하지 않았다.