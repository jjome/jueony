# 업무별 반복 치환 정의 저장소

## 자기 계약과 사용 계약

`MacroStore::open`은 호출자가 지정한 기존 로컬 프로필 디렉터리를 확인한다. 호출자는 현재 존재하는 업무의 `WorkspaceId`를 읽기와 변경마다 전달한다. 저장소는 업무 ID별로 `macro-definitions-{id}.json`과 전용 잠금 파일을 사용한다. 조회는 파일을 만들지 않는다. [저장소 코드](../src/macro_store.rs) · [업무 저장소](workspaces/store.md)

스키마 1의 정의는 이름, 찾을 템플릿과 바꿀 템플릿만 저장한다. 템플릿은 원래 문자열을 보존하며 레시피 생성 규칙으로 검사한다. 다시 실행할 때 호출 창은 새로 받은 변수 값을 현재 실행의 메모리에서 처리하고 미리보기를 만든다. [치환 레시피](macro_recipe.md) · [변수 입력](macro_dialog.md)

| 요청 | 결과 |
| --- | --- |
| `list(workspace)` | 선택 업무의 정의를 이름 순서로 반환한다. 파일이 없으면 빈 목록을 반환한다. |
| `save(workspace, name, needle_template, replacement_template)` | 이름과 템플릿을 확인해 정의를 저장한다. 같은 이름과 템플릿의 재시도는 기존 정의를 반환한다. 같은 이름에 다른 템플릿을 지정하면 이름 충돌을 알린다. |
| `remove(workspace, selected)` | 반환받았던 정의의 업무와 이름, 두 템플릿을 현재 파일과 대조한 뒤 제거한다. 이미 없으면 `false`다. 같은 이름의 정의가 바뀌었거나 다른 업무의 정의를 전달하면 오류다. |

이름은 UTF-8 512바이트까지 허용하며 대소문자를 구별한다. 빈 이름과 양끝 공백 또는 제어 문자가 있는 이름은 거절한다. 업무별 정의 128개, JSON 4MiB까지 읽고 쓴다. 지원 밖 스키마, 다른 업무에서 옮겨온 파일, 중복 이름, 추가 필드, 범위 초과와 잘못된 템플릿은 오류로 보고 기존 파일을 유지한다.

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 업무 범위를 확정한다 | 요청의 업무 ID로 상태와 잠금 파일을 선택한다. 읽은 스냅샷의 업무와 선택한 정의의 업무를 대조한다. | `MacroStore::workspace_path`, `decode_snapshot`, `remove` |
| 연결 지점을 따라가지 않는다 | 기존 로컬 업무 경로 확인기를 사용한다. 작업 동안 상위 디렉터리 핸들을 보유하고 열린 상태와 잠금 파일의 형식을 확인한다. | `CheckedDirectory`, `lock_writers`, `snapshot_bytes` |
| 쓰기 충돌에서 앞선 값을 보존한다 | 업무별 잠금을 얻은 뒤 최신 스냅샷을 읽는다. 임시 파일을 동기화하고 재검증한다. 대상의 내용이 여전히 같은지 확인한 뒤 한 번에 교체한다. 첫 저장에서는 나중에 생긴 파일을 덮어쓰지 않는다. | `MacroStore::update`, `MacroStore::publish` |

[Windows 저장소 검증](macro_store_tests.md) · [Rust 파일 잠금](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) · [Windows 재분석 지점](https://learn.microsoft.com/en-us/windows/win32/fileio/reparse-points-and-file-operations)

Windows 앱 저장소 테스트 6개가 통과했다. 별도 프로세스 경합과 업무 분리, 이름·두 템플릿만 저장, 파일 잠금과 디스크 바이트 유지, 실제 접합점 3개 방어를 검증했다. `build/rhwp-wrap/test-editor-macro-store-windows.log` SHA-256은 `fa222d01327621d3b9e46faa5285564c0574b34a01d5ad7c241f20ad5ab0e96e`다. 파일 심볼릭 링크는 Windows 권한 부족으로 선별 검증하지 않았다. 기존 업무 저장·연결 폴더 검사 15개도 통과했다.
