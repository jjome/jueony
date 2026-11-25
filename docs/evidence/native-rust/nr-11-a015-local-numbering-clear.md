# NR-11 A015 로컬 문단 번호 해제 승인

기준은 `670c664dbbe78719bcd5e4d6d61ee5d6a586b76f`, 구현 및 시험 소스는 `8995bd1d28b6063707541d5da23b72984971076c`이다.

AI 메뉴의 **현재 문단 번호 해제 검토…**(1675)는 현재 본문 문단의 번호 정의 ID와 수준을 기존 로컬 확인창에 표시한다. 일반 본문에 선택 없이 캐럿이 있고 기존 기본 번호 정의가 해석되는 경우를 지원한다. 승인은 같은 문서 인스턴스ㆍ탭ㆍ업무ㆍ리비전ㆍ캐럿에 묶이며 확인된 요청을 한 번만 소비한다. 적용 전에 같은 형식 사본을 저장하고 다시 열어 문단과 번호 정의 참조를 대조한 후 기존 수동 포트의 번호 해제를 호출한다. 글머리표·개요·사용자 지정 번호 정의 해제는 이 진입점의 범위 밖이다.

## 실행 결과

- 공식 준비 엔진 256패치, source ID `2d33cc40da36477e`. 준비 매니페스트 SHA-256 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`. 로컬 패치 256개의 이름과 SHA-256을 매니페스트와 각각 대조했다.
- `cargo check --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/n030-body-list/target --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests` 종료 0. 격리 worktree의 `build/rhwp-wrap/a015-local-670c664d/type.log` SHA-256 `2d6c56211751262cf77618db2f8920de6d0f0dd3179f928563bb92a558700457`.
- 동일 설정에서 `--bin jueony-editor-native --test native_r10_context_boundary`를 기능 플래그 없이 검사하여 종료 0. 동일 폴더의 `regular-r10.log` SHA-256 `9795c2647a9f68c23d05d8818f393d3decdc53c4be83408e1f53fab74faa6ca9`.
- 1673, 1674, 1675 각각 enum 내 단일 ID, AI 하위 메뉴, 숫자 매핑 시험 및 `WM_COMMAND` 분기가 있음을 정적으로 확인했다. `git diff --cached --check` 통과.

## 실행 대기

Windows 전체 링크가 진행 중이어서 이 후보는 타입 검사까지 수행했다. 합성 HWP/HWPX 테스트 함수 `synthetic_a015_numbering_clear_requires_single_approval`는 취소, 다른 탭/캐럿, 오래된 리비전, 승인 1회 소비, 동형식 재열기, 공유 번호 정의·인접 문단·원본 보존 및 단일 Undo를 단언한다. 링크가 가능한 차례에 같은 도구/캐시로 `cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/n030-body-list/target --bin jueony-editor-native synthetic_a015_numbering_clear_requires_single_approval -- --nocapture`로 실행한다. 실제 Win32 확인창의 취소·승인·포커스도 실행 대기다.
