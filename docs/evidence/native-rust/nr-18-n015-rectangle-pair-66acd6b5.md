# NR-18/N015 두 직계 본문 사각형의 읽기 투영

기준 `66acd6b5db6ab73c0344d92695041df2d1571239`. 기존 Win32 포인터 경로는 `PageBasicRectangle` 하나를 검사한다. `set_pointer_selection`이 이전 사각형 포커스를 지운 뒤 하나만 설정하므로 Ctrl+클릭이 두 개의 선택이나 활성 개체 순서를 유지하는 진입점은 없다. 기존 스키마 6은 단일 사각형만 저장한다.

독립 이후 호출에 사용할 `rhwp_wrap::Document::direct_body_rectangle_pair(page)`는 쪽에 후보가 정확히 두 개 있고 각각 기존 단일 투영의 직접 소유·변환·클립·겹침 검사를 통과할 때, 원문 구역·문단·컨트롤 순서로 두 개를 반환한다. 동일 소유 주소의 중복과 다른 쪽은 결과로 내보내지 않는다. 이 순서는 원문 순서이며 클릭 순서나 활성 개체를 뜻하지 않는다. 두 개 중 하나라도 적격이 아니면 배열을 반환하지 않는다. 기존 단일 페이지 투영과 저장 스키마, Window/File Command, 엔진 원본은 유지한다. 배열에는 저장이나 업무 전환 동작이 없다. 창이 이 포트를 사용할 때에는 각 클릭의 버전·쪽·주소 및 활성 개체를 따로 추적하고 기존 업무·정규 경로·내용 지문을 재검사한 뒤 하나의 보기 스냅샷을 원자 게시해야 한다.

Windows GNU의 기존 엔진 캐시에 래퍼와 작은 통합 표적만 직접 연결했다. [합성 시료](../../../engine/rhwp-wrap/tests/fixtures/direct-body-rectangle-pair.hwpx)는 기존 단일 사각형에서 직계 사각형을 하나 복제해 ID와 가로 배치를 달리했다. HWP/HWPX로 저장·재열기한 뒤 원문 주소 0/0/2와 0/0/3의 고정 순서, 다른 쪽·잘못된 쪽·단일·부적합 입력 거절, 단일 투영 유지와 투영 전후 저장 바이트 일치를 확인했다. 실측 1건 통과. 중복 주소 차단은 투영 결과의 소스 코드에서 확인했으며 동일 주소가 두 번 투영되는 엔진 입력은 제작하지 않았다. 기존 업무별 단일 선택 경로에는 변경이 없다. 두 개의 실제 HWND 선택·복원 및 업무 간 거절은 다음 창 통합 범위다.

~~~powershell
cargo test --offline --locked --jobs 1 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --test direct_body_rectangle_pair
~~~

실제 직접 링크 명령과 로그는 무시 경로 `build/rhwp-wrap/n015-rectangle-pair`의 `wrapper.ps1`, `pair.ps1`, `pair.log`, `engine.log`에 있다. 전체 앱 빌드는 실행하지 않았다.
