# NR-23 문서 명령 재생과 업무 양식 사본

본문 범위 치환을 실행하면 성공한 편집만 기록하며, 재실행 시 해당 문단의 편집 전 내용과 UTF-8 범위를 확인한다. 기존 본문 일괄 치환 레시피를 후속 명령으로 추가할 수 있다. 변수 선언은 텍스트, 64비트 정수, 불리언을 지원한다. 불리언 입력은 true 또는 false를 사용한다.

업무 양식은 원본 바이트를 받아 별도 편집기에서 매번 작업 사본을 연다. 어느 명령이든 실패하면 작업 사본을 폐기한다. 검토 객체로 출력 문서를 확인한 뒤 승인 객체로 새 파일에 저장한다. 기존 파일이 있는 경로에는 저장할 수 없다.

합성 HWP와 HWPX 검사에서 서로 다른 변수로 재실행, 검토 결과와 저장 후 재열기 결과, 원본 경로 저장 거절, 중간 명령 실패, 원본 바이트 보존을 확인하도록 구성했다.

## 재현

Windows GNU 도구와 검증된 pinned-rhwp 준비 소스를 사용한다. 준비 매니페스트의 기준 커밋, 패치 SHA-256 목록 및 sourceId를 이 worktree의 입력과 대조했다. sourceId는 1bf746d86ab660f6이다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr23/target --target x86_64-pc-windows-gnu --lib nr23_form
```

실행 로그는 build/rhwp-wrap/nr23/test.log에 둔다. 컴파일에는 scripts/Build-RhwpWrap.ps1과 같은 Windows GNU 링크 환경을 사용한다.

## 통합 범위

공용 등록은 라이브러리의 두 모듈 선언이다. 편집기 수동 입력 경로에서의 녹화 연결, 새 명령의 영속 저장, 구역·쪽·바탕쪽·표·개체 명령 및 기관 양식 승인 화면은 후속 통합 범위다.

## 검증 결과

Windows GNU rustc 1.93.1로 현재 라이브러리 테스트를 컴파일했다. 링크 입력은 원래 작업 폴더의 Windows GNU Cargo 캐시를 읽었고 테스트 실행 파일과 로그는 이 worktree에 저장했다.

- `build/rhwp-wrap/nr23/cached-tests.exe nr23_form` — 통과 1개. HWP와 HWPX를 모두 실행했다.
- `build/rhwp-wrap/nr23/cached-tests.exe macro_` — 통과 9개, Windows junction 권한 필요로 무시 1개. 로그는 `build/rhwp-wrap/nr23/macro-regression.log`에 있다.
- `git diff --check` — 통과.
