# NR-09 쪽 전환과 Undo의 페이지 트리 재사용

기준은 `57d8006c00e8b16fb3ef9f41297d2090a333b1fd`이다. Windows worktree의 준비 엔진 `51a97fdb577378f1`에서 매니페스트와 현재 패치 254개의 이름·SHA-256을 확인했다.

| 경로 | 기준 동작 |
| --- | --- |
| 일반 쪽 탐색 `browse_page` | 현재 리비전에서 대상 쪽 하나를 투영한다. 이 호출 자체에는 캐럿 조회가 없다. 이어지는 HWND 페인트의 캐럿 조회는 별도 경로다. |
| 본문 Undo/Redo | 새 리비전에서 캐럿 위치를 조정하고 `apply_edit → page_after_caret`을 호출한다. 캐럿 조회 뒤 같은 표시 쪽은 트리 재사용 경로를 사용하며, 다른 쪽은 새 트리를 만든다. 이후 페인트는 활성 캐럿을 다시 조회할 수 있다. |
| 셀 Undo/Redo | 셀 캐럿과 페이지를 조회해 동일 표의 행·열 주소를 확인한다. 이 경로는 실험 범위에서 제외했다. |

복원 전 화면의 투영을 복원 후 리비전에 전달하면 쪽 번호가 같아도 본문과 좌표가 달라질 수 있다. 검토한 대안은 Undo/Redo를 포함한 `page_after_caret`에서 **이미 새 리비전에 대해 캐럿을 구한 직후**, 해당 캐럿의 쪽에 한해 기존 트리를 요청하는 것이다. `build_page_tree_cached`의 캐시 미스와 일반 빌드가 같은 `build_page_tree(page_num)`을 호출하고, 여기서 머리말·꼬리말 오버라이드와 물리 캡처를 지정하지 않는 것을 확인했다. `reuse_cached_page_render_tree`는 같은 엔진 객체에서 쪽 슬롯을 조회하고 슬롯이 비어 있으면 같은 빌드 경로로 돌아간다. 이 조건은 캐럿 조회 도중 해당 쪽 슬롯이 준비될 수 있음을 설명한다. 모든 본문 유형에서 그 슬롯이 채워지거나 동일 투영을 낸다는 실행 증거는 아직 없다.

[실험용 한 줄 패치](nr-09-57d8006c-cross-page-reuse.patch)는 성공한 캐럿이 가리키는 쪽에서만 기존 트리를 요청한다. 캐럿 조회 실패 시의 표시 쪽 폴백과 전체 페이지 투영 옵션은 유지한다. 쪽 탐색, 화면의 두 번째 캐럿 조회, 셀/표 경로는 이 실험 범위에 포함하지 않았다. 기존 캐시 경계를 재사용하므로 준비 엔진 패치나 새 캐시 키·수명은 추가하지 않는다.

Windows에서 `git apply --check --unidiff-zero docs/evidence/native-rust/nr-09-57d8006c-cross-page-reuse.patch`와 `git diff --check`를 통과했다. [이전 위상 계측](nr-09-a9741aba-edit-phases.md)의 쪽 경계 치환 투영 p50 29–58ms는 실험의 근거이며 이 기준의 개선 수치는 아니다. 합류 판정에는 동일 바이너리의 대조 경로에서 73쪽과 4쪽 HWP/HWPX를 모두 실행해 새 쪽과 같은 쪽의 캐럿·페이지 지문, 화면, Undo/Redo 및 원본 바이트를 대조하고 CPU·빌드 부하와 별도 투영 시간을 남겨야 한다. 이번에는 새 Windows 릴리스 빌드와 실측을 시작하지 않아 제품 변경과 합류 판정은 보류했다.

## fc417d81 후속 검수

정규화 커밋 `bfba68c05ba44377009fdcbbf74562173c82106d`에서 `git diff --unified=0`으로 원래 기준의 패치를 재생성했다. `git diff --check 57d8006c..bfba68c0` 및 두 기준의 `git apply --check --unidiff-zero`가 통과했다. `fc417d813c00021b43514247951aa37a970057ae`에도 검수 파일만 옮겼다.

[작은 합성 포트 프로브](nr-09-fc417d81-small-projection.rs)는 HWP/HWPX를 각각 저장 후 개방하고, 둘째 쪽의 한글 치환·Undo·Redo에서 각 리비전의 동일 캐럿을 두 번 조회한다. 표시 쪽 인자를 첫째 쪽과 둘째 쪽으로 줘 기존 포트의 강제 생성·재사용 분기를 모두 실행했다. 두 형식의 6개 상태에서 캐럿 쪽과 x/y/높이, 전체 `PageLayout` 값, 조회 전후 인코딩 바이트가 일치했다. Undo 본문과 Redo 본문을 확인했고 Redo 인코딩은 치환 직후와 정확히 같았다. 계측 로그는 각 상태에서 `reuse=false`와 `reuse=true`를 모두 확인했다.

실행은 기존 `a9741aba` 계측 Windows GNU 릴리스 라이브러리와 엔진 `51a97fdb577378f1`을 사용했다. `fc417d81`에서 관련 래퍼 투영 함수의 동작은 유지되지만 이 프로브는 새 기준의 전체 바이너리나 한 줄 패치를 실행한 시험이 아니다. 강제 생성 후 재사용 순서여서 시간값은 성능 증거에서 제외한다. 73쪽, HWND 픽셀, IME 및 최신 기준 릴리스는 미실행이다.

재현은 기존 계측 타깃의 `release/deps`에서 `libjueony_editor_native*.rlib`를 찾고, 고정 Rust 1.93.1과 llvm-mingw 20261117의 링커로 소스를 링크한다. `rustc --edition 2024 --target x86_64-pc-windows-gnu -C opt-level=3 -C linker=<llvm-mingw-gcc> -L dependency=<target-release-deps> -L dependency=<host-release-deps> --extern jueony_editor_native=<rlib> <probe.rs> -o <probe.exe>` 실행 후 프로브 종료 코드가 0인지 확인한다.

| 산출물 | SHA-256 |
| --- | --- |
| 사용 라이브러리 | `02b446078daf1125fdbfa9564a7edbea9397dee7dabd28b68b91c29b4eb547e9` |
| `build/rhwp-wrap/nr09-phases/small-projection.exe` | `9bce8382f57695ed8f7290c3dbfa85b58ecf3fed267ac3d81aaE4ee9ac57044c` |
| `build/rhwp-wrap/nr09-phases/small-projection.log` | `9abfff6d4132cf20dfc54597996df75ac20e251b600dec96f3851fef3a810fba` |
