# NR-16 작업 01 통합 인계

검사 기준은 로컬 main의 `ffd607f4c5f0c3fdef3662a8e73973e79cc25bbb`다. 작업 브랜치 `codex/jueony-parallel-01-tabs`, worktree `C:/Users/jjome/.codex/worktrees/ecc9/jueony`에서 이 커밋을 체크아웃했다. 직전 검증 후보 `f1530e18`과 기준의 `apps/editor-native`, `engine` Git diff는 비어 있다. 당시 작업 12의 성능 제품 합류는 별도 후보 준비 중이었다.

## 작업 01의 검증 범위

- 실제 격리 Win32 탭에서 Ctrl+Tab·Shift+Ctrl+Tab, 닫기 취소, 탭별 Undo·파일 바인딩·선택·배율·스크롤 및 UIA·TSF 노출 격리를 검증했다. 최초 탭 후보는 `69327c45`다. 파일·업무·프로필에 맞춰 복원하는 보기와 강제 종료 후 HWP/HWPX 복구에는 별도 통합 검증 근거가 있다. [NR-16](../../native-rust-progress.md#nr-16) · [NR-17](../../native-rust-progress.md#nr-17) · [독립 릴리스·복구 검수](nr-26-59c36598-release-desktop.md)
- 후속 Win32 합류의 기능별 근거는 진행 문서에 기록돼 있다. 최근 범위는 시작 보기 백업·가져오기, 양형식 문자 글머리표·점 메모 삭제, 문단 간 드래그 및 테스트 프로세스 종료 수정이다. [보기·메모 독립 검수](nr-26-69bee461-memo-view-release.md) · [글머리표·메모 삭제 독립 검수](nr-26-1e233aa2-bullet-memo-release.md)

## 고정 기준의 일반 릴리스와 전체 Cargo 회귀

`ffd607f4`를 체크아웃한 상태에서 Windows GNU 기본 기능 설정으로 아래 두 명령을 순차 실행했다. 전체 Cargo는 비활성 Win32 데스크톱과 지정 worktree 아래의 별도 테스트 프로필을 사용했다.

```powershell
cargo build --manifest-path apps/editor-native/Cargo.toml --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --release
cargo test --manifest-path apps/editor-native/Cargo.toml --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --release --all-targets --no-fail-fast -- --test-threads=1
```

- 일반 릴리스와 전체 Cargo의 종료 코드는 각각 `0`이다. 실행한 47개 타깃에서 367건 통과, 0건 실패, 26건 기본 제외였다. 기본 편집기 타깃은 161건 통과·18건 제외 후 정상 종료했다.
- 고정 rhwp는 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 소스 ID는 `1bf746d86ab660f6`이다. 준비 매니페스트의 패치 253개 이름과 SHA-256이 `engine/patches`와 일치했다. 일반 릴리스 편집기 실행 파일 SHA-256은 `0f4bc9915e61cb2618babb7149bfcef5061ea25e4aad2e5ff9eadf3e538e1cec`이다.
- 지정 worktree의 `build/rhwp-wrap`에 기준 SHA `nr01-final-tested-head.log`, 릴리스 `nr01-final-release.log`, 전체 테스트 `nr01-final-cargo-all.log`, 종료 코드 `nr01-final-exits.log`를 보관했다. 확인 시점에 main에 추가된 `5cd42a92`의 변경은 진행 문서와 작업 상태 CSV에 한정됐다.

## 전체 소프트웨어 작업표

[구현·검증 계획](../../149-native-rust-work-plan.md), [진행 문서](../../native-rust-progress.md), [작업 상태 CSV](../../native-rust-work-status.csv)를 `ffd607f4`에서 대조했다. 26개 NR 중 구현·검증 완료 4개, 부분 22개다. [이관표 CSV](../../native-rust-migration.csv)의 실행 행(`kind=TASK`)은 246개다. 구현은 완료 11개·부분 65개·계획 170개이고, 검증은 완료 9개·부분 66개·미실행 171개다.

아래 집계는 이관표의 기재 상태로, 기능 구현·추가 통합·행 단위 확인의 조사 대상을 보여준다. 진행 기록에서 해당 기능의 일부가 이미 검증된 행도 있다. 예를 들어 `G128`은 계획 행이며 `1e233aa2`에서 점 메모 편집·삭제가 검증됐다. 남은 메모 범위에는 범위 및 표 셀 메모가 있다. `A047` 병합 셀 분할과 `G109` 본문·표·중첩 표 찾기 및 안전한 바꾸기는 구현 완료·검증 부분으로 기록돼 있다. 두 항목의 잔여 검증 환경은 행과 개별 근거에서 판단한다.

| 기능군 | 실행 행 | 구현 완료 | 부분 | 계획 |
| --- | ---: | ---: | ---: | ---: |
| 업무·채팅·폴더 | 4 | 1 | 3 | 0 |
| AI·Agent | 21 | 1 | 2 | 18 |
| 참고 자료·검색 | 11 | 0 | 4 | 7 |
| 매크로·업무 양식 | 7 | 0 | 3 | 4 |
| 파일·저장·복구 | 26 | 0 | 8 | 18 |
| 본문·입력·찾기 | 15 | 1 | 5 | 9 |
| 글자·문단·스타일 | 25 | 0 | 5 | 20 |
| 표·셀·계산 | 43 | 2 | 9 | 32 |
| 쪽·구역·용지 | 23 | 0 | 5 | 18 |
| 머리말·각주·필드·책갈피 | 9 | 0 | 2 | 7 |
| 개체 | 1 | 0 | 0 | 1 |
| 화면·메뉴·단축키 | 11 | 1 | 3 | 7 |
| 상태·환경·복원 | 21 | 4 | 1 | 16 |
| 보안·검토·메모 | 1 | 0 | 0 | 1 |
| 출력·변환·교정 | 3 | 0 | 3 | 0 |
| 구조·배포·최종 검수 | 25 | 1 | 12 | 12 |

소스 후속 작업의 근거로는 [NR-11](../../native-rust-progress.md#nr-11)의 개요·그림/체크 글머리표·새 번호 정의·교차 형식 스타일 리소스 이식, [NR-14](../../native-rust-progress.md#nr-14)의 복합·중첩 누름틀 및 범위·표 셀 메모, [NR-16](../../native-rust-progress.md#nr-16)의 Session과 UI controller 분리(`R12`), [배포 체크리스트](../../native-rust-progress.md#모듈실행-기반배포최종-검수)의 기관 배포용 오프라인 자산·허용 서버 정책(`N045`)이 있다.

## 실환경 검수 대기

| 필요한 환경 | 남은 검수와 진입 조건 |
| --- | --- |
| 독립 한글 2024와 비교 문서 | 복합 HWP/HWPX 코퍼스 재편집·재열기·인쇄/PDF 조판 비교. 설치된 한글의 버전을 확인하고 동일 원본·복구본과 결과를 대조한다. [NR-08](../../native-rust-progress.md#nr-08) · [NR-26](../../native-rust-progress.md#nr-26) |
| 실제 Windows 입력과 접근성·표시 장치 | 물리 두벌식, 앱 간 클립보드, 화면 읽기, 다중 모니터·DPI와 실제 장치 전환. 입력과 포커스를 소유할 테스트 세션과 클립보드 검수 권한이 필요하다. [NR-04](../../native-rust-progress.md#nr-04) · [NR-16](../../native-rust-progress.md#nr-16) |
| 실제 프린터·드라이버 | 1·2·4쪽 모아찍기와 홀짝·역순의 물리 출력. 실제 프린터 및 큐를 지정한 뒤 메모리 GDI에서 확인한 순서·배치와 대조한다. [NR-07](../../native-rust-progress.md#nr-07) · [NR-19](../../native-rust-progress.md#nr-19) |
| 별도 Windows 계정·공유 저장소와 공급자 실계정 | 별도 계정의 ACL·공유 잠금, 배포 환경의 실제 연결·인증을 검수한다. 테스트 계정, 공유 경로, 승인된 공급자 자격증명과 연결 환경이 필요하다. [NR-17](../../native-rust-progress.md#nr-17) · [NR-20](../../native-rust-progress.md#nr-20) · [NR-26](../../native-rust-progress.md#nr-26) |
| 오프라인 클린 설치 환경과 배포 권한 | 원자 교체 가능한 폐기 프로필에서 설치·저장, 실제 파일 연결·서명과 외부 배포를 검수한다. [NR-25](../../native-rust-progress.md#nr-25) · [NR-26](../../native-rust-progress.md#nr-26) |

작업 01의 완료 판단은 로컬 통합과 그 검증에 적용한다. 전체 이관과 출시 판단은 기능별 구현 및 검수 근거를 따른다.
