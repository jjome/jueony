# NR-17 현재 문서 이력의 원본 복원

기준 `45d2c26c`. 왼쪽 업무 패널의 현재 문서 이력에서 저장본을 선택하고 **복원**을 누른다. 기본 선택이 취소인 확인창에 선택한 저장본 이름, 현재 파일 교체, 미저장 변경의 폐기 여부를 보여 준다. 확인 뒤 활성 탭과 문서 개정을 확인하고 정확한 Git 버전의 승인 토큰을 복원 서비스에 전달한다. 업무 개정·디스크 바인딩·파일과 상위 폴더 수정 금지 재검증은 서비스에서 수행한다.

성공 시 같은 탭의 편집기 핸들과 저장 상태를 바꾼다. 첫 페이지와 본문 시작점에서 캐럿·선택·검색·IME 상태를 초기화한다. 새 이력 성공과 디스크 복원 후 이력 실패는 서로 다른 안내로 표시한다. 이력 선택기의 한글 이름, 두 저장본 비교, 현재본 비교 경로는 유지한다.

오프라인 Windows GNU 대상에서 준비 엔진과 Gitoxide 캐시를 재사용했다. 실행 대상은 실제 비활성 데스크톱의 왼쪽 이력 버튼, 저장본 선택기 및 확인창이다. 테스트는 합성 HWP/HWPX, 격리 프로필, 임시 업무 루트만 사용한다.

```powershell
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr17-restore/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests history_picker_restores_both_formats_and_rechecks_late_protection -- --nocapture
```

기존 이름과 두 비교 경로는 같은 테스트 바이너리의 `history_pane_compares_two_saved_versions_in_both_formats`로 검사한다.

두 Win32 표적 모두 종료 0. HWP와 HWPX에서 확인 취소와 확인창 중 늦은 파일 잠금은 디스크 및 미저장 버전을 유지했다. 승인 성공은 같은 탭의 새 핸들, 깨끗한 저장 상태, 캐럿 0, 과거 원본과 새 Git 저장본의 바이트 일치를 확인했다. 기존 한글 이름과 두 저장본·현재본 비교도 통과했다. 이력 쓰기 실패 안내는 제품 분기에서 구분하며, 실패 주입 실행 근거는 복원 서비스 단계에 있다.

- 실행 로그 build/rhwp-wrap/nr17-restore/restore-ui-isolated.log, SHA-256 bbf9e8eb522907e25aed1636371d727e6e165cfbed2075b51e7d41028fa0ca61
- Win32 테스트 바이너리 jueony_editor_native-c7a952e0f66a752e.exe, SHA-256 622b139dcbef31168c22fdb02dc69eea220aea783df8228cdfb905a8d11931f6

처음 단일 기능 플래그로는 기준의 Agent 테스트 임포트가 해석되지 않았고, 샌드박스 실행은 새 데스크톱 생성이 0x80070005로 거절됐다. 최종 실행은 위 두 플래그로 컴파일한 같은 바이너리의 각 필터를 --test-threads=1 --nocapture로 별도 비활성 데스크톱에서 실행했다. 실제 사용자 파일·프로필, 일반 설치 키트, 전체 Cargo는 이번 범위에 포함하지 않았다.
