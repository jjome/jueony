# Windows 복구 통합 검증 · 160068e6

`160068e606aa44e5448699d2be9481f94aa57846`과 01 복구 후보 `cfd49b7abc12236844bb492f2b2ce8ce0ca8ff55`를 병합했다. 검증한 제품 트리는 `f1cc86729032d18519fa993186062aa29c2e4f15`다. 유일한 내용 충돌인 `document_menu.rs`에서 출시용 책갈피 1599, 표 행 삭제 1751, 열 삭제 1752 및 각 ID 검사를 보존했다. 폐기한 시험 ID 900은 등록하지 않는다.

## 격리 Windows

**25개 표적 통과.** 필터마다 새 테스트 프로세스와 폐기 프로필을 사용했다. 캡션·채팅 계열은 `JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD=1`로 중첩 시험 프로세스를 생략하고 그 프로세스의 단일 새 비활성 데스크톱에서 실행했다. 채팅 너비 재시작은 이번 실행에서 `ERROR_BUSY` 없이 통과했다. 폴더 안의 테스트들은 자체 데스크톱 생성 계약을 따른다. OS 클립보드를 여는 테스트는 실행하지 않았다.

| 범위 | 확인 |
| --- | --- |
| 책갈피·N045 | 출시 메뉴에서 합성 승인, 제공자·모델·기관 정책 거절, 오래된 대상·Undo·재열기. 참고 자료의 합성 정책과 질문 검색. |
| 채팅·집중 보기 | 너비·입력·마우스와 재시작, 두 형식 집중 보기 복원. |
| 표 삭제·말단 PNG 자르기 | 두 형식의 지원 소유자, 복합 선택/소유자 거절, 원본·선택·Undo·재열기. PNG 삭제는 합성 게시와 HGLOBAL 핸들·바이트 확인 이후 실행. |
| PNG 배경·미주 | 첫 페이지 배경 적용·Undo·재열기, 합성 PNG 선택·취소, 양형식 PDF의 Windows 인쇄 래스터. 양형식 미주 선택 재시작 및 각주 삽입의 표·개체 소유자 거절. |
| 원본·목록·레시피 | 파일 세션과 외부 원본 변경, 주입한 렌더 실패·이력 보호, 목록 적용·해제·복제, 업무 레시피 이름·템플릿·변수와 셀/빈 표 재생. |

첫 일괄 스윕에서 PDF 래스터는 환경 변수가 없어 종료 101이었다. PNG 파일 선택은 콜백 예외 종료 `0xC000041D`였다. 새 전용 프로필에서 `JUEONY_G055_VISUAL_OUTPUT`을 지정해 배경 시험이 양형식 PDF 8개를 생성하게 한 뒤 래스터와 파일 선택을 별도 프로세스로 다시 실행해 모두 통과했다. 원 실행은 `win32-status.log`와 `cases/<필터>/test.log`, 정상 재실행은 `g055-followup/status.log`와 각 테스트 로그에 있다.

## main 근거

`dd6b50d4`의 [날짜 근거](nr-22-n033-calendar-evidence.md), [목록 재적용](nr-11-a014-a015-stored-list-reapply.md), [업무 레시피](nr-23-workspace-recipe-review.md)는 제품 트리와 Git blob이 각각 일치한다. 공유 진행표 세 파일은 이 브랜치에서 편집하지 않았다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW와 고정 엔진 `51a97fdb577378f1`의 기존 오프라인 캐시를 사용했다. 체크아웃 패치 SHA-256 254개가 준비 매니페스트와 일치했다. 로그는 `build/rhwp-wrap/integrate-2229`에 있다.

```powershell
$qa = 'build/rhwp-wrap/integrate-2229'
foreach ($filter in Get-Content "$qa/filters.txt") {
    & "$qa/editor.exe" $filter --include-ignored --test-threads=1 --nocapture
}
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

격리 앱 바이너리는 `native-isolated-desktop-tests,model-loopback-tests` 기능을 사용했다. 프로필·로밍·임시 경로는 worktree 안에서 분리했다. 일반 릴리스는 종료 0으로 편집기·문서 CLI·업무 CLI를 생성했다. 출시 PE의 UTF-16 데이터에는 실제 책갈피·행 삭제·열 삭제 메뉴의 문구가 있고 시험용 문구는 없었다.

전체 오프라인 Cargo는 종료 0, **56개 타깃에서 424건 통과, 0건 실패, 28건 기본 제외**였다. `question_search_completion_date_generalization` 날짜 코퍼스도 통과했다.

| 로그 | SHA-256 |
| --- | --- |
| `release.log` | `07ab5dc7628cb03911a977eab62f0664a4cd43bbca4eca87c3d714d38862fafd` |
| `cargo.log` | `02ee24ac809659b582d35702780191af34c0b60f2f7b549516e8a92a685d748b` |
| `win32-status.log` | `e0e03cb8d7033286a08c10e99c3d9a01158c62824cb93c0fb9a5863940a99d69` |
| `g055-followup/status.log` | `27a3ede9c099d70f687a9ffc2c12258d7c35d4aaa77190636753dc302e6d08c1` |

실제 사용자 프로필·키·클립보드, 외부 공급자·기관망, 물리 입력·IME, 독립 한컴 한글은 미실행이다.
