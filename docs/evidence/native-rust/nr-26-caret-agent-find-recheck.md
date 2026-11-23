# NR-26 끝 캐럿, 격리 Agent, 찾기·서식 재검수

작업 17 · R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

각 기준을 독립 경로에 Git 아카이브로 풀고 모든 아카이브의 커밋 ID를 확인했다. 엔진 준비 스크립트, 엔진 커밋과 패치 253개는 기존 검수 캐시와 같다. `f71f6bae`에서 래퍼에 기존 잠금 버전의 `serde_json` 의존이 추가돼, 같은 캐시 버전을 래퍼 컴파일에도 연결했다. [고정 엔진과 빌드 절차](nr-26-ae5f0b50-checkpoint.md#재현)

## 끝 캐럿 · 379d43a0

기준 `379d43a08329e2a85a5cf12b24df205042263bf4`의 아카이브 SHA-256은 `440924cea6b97ddfb0e5f5940f7f316868859455204cdd6dd66fd0ce050c2120`이다. `nested_cell_snapshot.rs`를 고정 기준의 라이브러리에 링크하고 `--require-end-caret`로 실행했다. 두 형식 모두 이모지 뒤 UTF-8 경계를 디스크에 저장하고 문서와 보기 저장소를 다시 열어 주소와 1쪽 좌표를 복원했다. 문단이 줄바꿈되므로 끝 위치의 Y가 내부 위치보다 크다. 두 형식 모두 F5 역방향 앵커·포커스와 네 셀 영역을 다시 읽었고 원본 파일 바이트는 유지됐다.

| 형식 | 끝 좌표 및 높이 (DIP) |
| --- | --- |
| HWP | (271.773, 249.773), 높이 13.333 |
| HWPX | (271.773, 259.773), 높이 13.333 |

로그 `build/task17/379d43a0/exact/caret-verified.log`의 SHA-256은 `705b910161d87e89df092c8d802e991b534ef62cb5699ec9f706aed14f303da6`이다. [엄격 실행의 인수](nr-26-64033d63-agent-checkpoint.md#중첩-셀-이모지-엄격-회귀)

## 격리 Agent · 64033d63

기준 `64033d632d10a478f51bf5d4ce926368a7a78d9e`의 기존 아카이브와 라이브러리를 재사용했다. 합성 테스트 소스에서 모델 메뉴 1건과 양형식의 도구 시나리오 10건을 각각 별도 테스트 자식 프로세스로 실행했다. 테스트 스레드는 창을 만들기 전에 자기 비활성 데스크톱에 연결한다. 자식 프로세스 종료로 데스크톱 핸들 수명이 끝나며 테스트 실행기는 동작 로그와 종료 코드 0을 모두 검사한다. 사용 중인 Windows 데스크톱을 전환하지 않았다.

11개 자식이 모두 통과했다. 두 채팅의 합성 모델과 오래된 설정 승인 거절, HWP·HWPX별 Escape·닫기 취소, 오래된 문서 버전 거절, 승인 적용과 한 번의 Undo, 소유 창 닫기 및 모든 도구 시나리오의 원본 바이트 보존을 확인했다.

이전 빌드 절차에서 테스트용 소스와 출력의 폴더 이름을 `overlay-child-final`, `overlay-child-final-build`로 지정한다. 생성한 바이너리를 다음과 같이 실행한다. [기존 소스 아카이브와 테스트 빌드](nr-26-64033d63-agent-checkpoint.md#격리-win32-실행)

```powershell
$root = 'build/task17/64033d63'
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/overlay-child-final-build/editor-app-tests.exe" `
  -OutputDirectory "$root/children-final"
```

`build/task17/64033d63/children-final/agent-children.json`의 상태는 `AUTOMATED_PASS`, SHA-256은 `e60799d157a8246d5ab5a761b3db9956970a8831b5f4df24b3fa7a4156075325`다. 같은 폴더의 시나리오별 로그와 자식 코드가 JSON에 연결돼 있다.

## 찾기·서식 · f71f6bae

기준 `f71f6bae3e2a8f7ab5c6d71443886e1aa2f509c1`의 아카이브 SHA-256은 `bb71b99bbe21dddbe76744ad7b8a4900283fec7b4367345d787f29596bbcd31d`이다. `checkpoint_cell_find.rs`를 고정 기준의 라이브러리에 링크해 `nested-cell-search.hwpx`에서 만든 HWP·HWPX를 검사했다. 주변 직접 셀과 중첩 셀을 분리해 조회하고 이모지가 포함된 UTF-8 범위와 표시 조각을 확인했다. 중첩 셀을 바꾼 뒤 오래된 결과 재사용을 거절했고 Undo·Redo 및 사본 재열기에서 적용 범위와 원본 보존을 확인했다.

아카이브의 아래 Rust 통합 테스트는 `rustc --test`로 같은 편집기 라이브러리에 링크해 실행했다. [Rust 연결 명령의 공통 옵션](nr-26-0d3a8d4a-checkpoint.md#재현)

| 로그 · `build/task17/f71f6bae/exact` | 결과 | SHA-256 |
| --- | --- | --- |
| `find-verified.log` | 직접·중첩 찾기 및 치환 사본, 양형식 통과 | `a02f3f5871e2eb5e352ef5de0d19b4307fe7c01338958462f6e95916d8c75534` |
| `native_body_search.log` | 본문 찾기와 일괄 바꾸기 2건 통과 | `ee1df57e5da78077f89abae8e88990d7824444ccc22f39b6655cae9600042674` |
| `native_character_format.log` | 굵기·기울임, 밑줄, 문단 정렬 3건 통과 | `803c41d94067383fec79dcd982aff29ec571e7cc3c2da8810219a4bd3d6b4ecd` |
| `native_paragraph_tabs.log` | 문단 탭 위치 1건 통과 | `e64c6feabc6362ddf6499c01b8d15f3a335b7120df7c462800c64b4e4abf89b9` |
| `native_section_tabs.log` | 구역 기본 탭 간격 1건 통과 | `79a4f89a2837f1ec8b77e397a14550e45b7c7aaf0dc9f013dc4041b6ae2a20e7` |

실제 F5·탭 전환, 찾기·서식 대화 상자의 사용자 조작, 화면 읽기·IME, 외부 Agent 실계정, 한글 2024, 물리 인쇄와 최종 출시는 `NOT_RUN`이다.
