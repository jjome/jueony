# NR-14 A022 직속 머리말·꼬리말 삭제의 로컬 AI 검토

기준 `740c4399c81b1927c03a891125cf40c167ef5193`, 구현 `6a0c77118a8ef56c0e28eacdf3531e5c8906053e`, 후보 `codex/a022-local-740c4399`. AI 메뉴에 예약한 1671·1672의 전체 ID 중복과 G079 1804–1807 보존을 정적으로 확인했다.

현재 본문 캐럿과 표시 쪽에 직접 선언된 단순 단일 문단 머리말 또는 꼬리말이 검토 대상이다. 빈 선언도 포함한다. 공용 확인창에 선언 구역·적용 쪽·현재 쪽·원문 전체를 표시하며, 빈 선언에는 빈 내용 표시를 사용한다. 이 선언을 이어받는 쪽의 표시가 바뀌거나 이전 구역의 정의가 보일 수 있음을 조건부로 안내한다. 검토 준비는 뒤쪽 쪽을 순회하지 않는다.

공용 로컬 세션에서 명시 승인한 요청만 적용 메시지를 받는다. 적용 시 탭, 편집기 소유자, 리비전, 구역, 캐럿, 표시 쪽, 선언 주소와 원문을 다시 대조한다. 지원을 벗어난 깊은 구조와 원본·이웃 보호는 기존 수동 삭제 포트를 그대로 사용한다. 수동 메뉴 및 메시지를 변경하지 않았다. 공급자, 키 및 네트워크를 호출하는 경로가 없다.

```powershell
$common = @('--offline','--locked','--jobs','1','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/n030-body-list/target')
cargo check @common --bin jueony-editor-native --test native_r10_context_boundary
cargo check @common --tests --features native-isolated-desktop-tests,model-loopback-tests
```

공식 256패치 엔진 `2d33cc40da36477e`과 격리 프로필에서 두 타입 검사가 통과했다. 검증 로그는 `build/rhwp-wrap/a022-local-740c4399/r10.log`와 `type.log`에 있다. 신규 실제 메뉴 표적은 `a022_regular_ai_menu_deletes_only_the_confirmed_direct_story`이다. 양형식의 취소, 승인 후 쪽 변경 거절, 상속 위치 거절, 이웃·원본 보호, 같은 형식 재열기와 단일 Undo를 검사하도록 작성했다. 이번에는 공유 릴리스 링크와 겹치지 않게 실행을 보류했다.

보완에서는 굵기 읽기 전제 대신 기존 A022의 단일 문단 텍스트·삭제 검증을 사용한다. A021 메뉴에서 만든 빈 직속 선언을 A022 메뉴로 삭제하고 한 번 Undo해 빈 선언으로 복구하는 HWP/HWPX 표적을 확장했다. 최종 타입 로그는 같은 디렉터리의 `r10-final.log`, `type-final.log`다.
