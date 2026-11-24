# a14a5653 다섯 기능 통합 검증

제품 기준은 `a14a5653`, 검사한 소스는 `8c494895d7ebc96dd91a8ddba0b5d28615c3c35d`다. G023 `f312aff2`, A009 `2665893e`, N033 `0130e79d`, G082 `57a18d0d`, G087 `8c494895`를 이식했다.

## 메뉴 및 격리 Win32

1575 글자 스타일, 1576·1577 홀수·짝수 쪽 그라데이션, 1578 셀 안 여백, 1579 쪽 그라데이션, 1580·1581 머리말·꼬리말 삭제, 1741·1742 모양 복사·적용을 유지했다. A009 문단 스타일 이름 변경은 1582다. 빈 표는 기존 업무 반복 치환 정의 메뉴와 하위 검토 창을 사용한다. G023의 Alt+Space, Ctrl+Alt+Space, Ctrl+Shift+-는 기존 단어 삭제, F3 및 TSF 테스트와 함께 검증했다.

준비 엔진 패치 SHA-256 254개를 대조했다. 비활성 Win32 데스크톱과 별도 프로필에서 앱의 표적 필터 26개가 통과했다. 최초 검수 스크립트는 필터의 콜론을 로그 파일명에 사용해 Windows에서 중단됐다. 로그 이름을 수정하고 동일 바이너리에서 모든 필터를 재실행했다.

- G023은 HWP·HWPX 일반 본문과 직접 셀에서 세 Unicode 문자의 삽입, 역선택 대체, 합성 조합 중 보존, Undo와 저장·재열기를 확인했다.
- A009는 두 형식에서 취소·충돌·바뀐 대상 거절, Undo/Redo, 새 이름과 문단 스타일 연결 및 직접 서식 보존을 확인했다.
- G082는 두 형식에서 단일·일괄 승인 편집의 실제 결과 기록, 한 리비전, Undo/Redo와 재열기를 확인했다. 두 번째 항목 오류와 적용 실패는 결과 기록과 편집 이력을 생성하지 않았다.
- G087은 두 형식에서 업무별 레시피, 빈 문단 사전검사, 검토 취소와 중복 경계, 단일 Undo 및 저장·재열기를 확인했다. 자동 너비를 검증했다.
- HWP·HWPX·TXT·MD의 정확 문자열과 질문 검색, PDF·DOCX·XLSX 승인 모달, 원본 교체 및 업무·채팅 변경 시 전송 차단, 합성 N045 정책을 확인했다. 전송 성공 사례는 로컬 루프백을 사용했다.

## N033

고정 코퍼스 22개 질문과 별도 변형 테스트를 포함한 4건이 통과했다. 직전 기준과 정확 문자열 결과 JSON 22행을 대조했고 달라진 행은 0개였다. 질문 검색의 Top 1은 13/18, 정답 문서 적중은 16/18, 근거를 모두 찾은 경우는 13/18이었다. 최신본 Top 1은 3/4, 무답 오탐은 0/4였다. 별도 변형은 6/6이며 무답 오탐 0/2였다. 최신본 한 건은 첫 결과에 오르지 못했다.

로그는 `build/rhwp-wrap/a14-five-way/`의 `win32-final-status.log`, 필터별 로그, `n033-corpus.log`에 있다. 실제 기관 계정·키·외부 전송, 물리 한국어 IME, 한컴 한글 직접 비교는 미실행이다.

보존한 메뉴의 실제 모달도 직접 실행했다. 그라데이션, HWPX 셀 안 여백, 양형식 머리말·꼬리말 삭제 검사 3개가 추가로 통과해 전체 표적 필터 수는 29개다. 추가 로그는 `menu-preservation-status.log`다.

## 릴리스와 전체 오프라인 Cargo

기본 기능 릴리스 빌드, 편집기 전체, 엔진 래퍼 전체가 모두 종료 코드 0이었다. 편집기는 **413 통과·0 실패·27 기본 무시**, 엔진 래퍼는 **132 통과·0 실패·0 무시**였다.

```powershell
$common = '--release','--locked','--offline','--jobs','3','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/four-way/cargo-target'
cargo build @common --manifest-path apps/editor-native/Cargo.toml
cargo test @common --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml -- --test-threads=1
```

같은 작업 트리의 검증된 오프라인 의존성 캐시와 별도의 임시 프로필을 사용했다. 로그는 `cargo-release.log`, `cargo-full.log`, `cargo-wrapper.log`, `cargo-status.log`다.
