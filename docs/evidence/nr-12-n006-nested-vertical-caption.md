# NR-12 N006 깊이 1 중첩 표의 위·아래 캡션 읽기

기준은 `80967c749272ae2785be242522edf5b0bbf5ab90`이다. 고정 엔진 `2d33cc40da36477e`(256패치)의 `renderer/layout/table_layout.rs`는 위와 아래를 각각 배치한 뒤 기존 좌우와 같은 `layout_caption` 호출에 부모 셀 컨텍스트와 `CaptionOwner`를 넘긴다. 두 방향 모두 본문의 같은 부모 셀·문단·컨트롤, 모델 캡션과 일치하는 전체 렌더 런, 부모 셀 및 페이지 클립을 검증한 경우에만 메뉴 1700에서 읽는다. 기존 G125 수집은 오른쪽 넘침에만 적용한다.

- Windows 래퍼의 `table_projection::paper_boundary_tests --test-threads=1`은 4개 통과했다. HWP·HWPX 각각 위·아래 한 줄을 읽고 같은 형식으로 재열어 결과와 원본 인코딩을 비교했다. 부분 클립, 두 문단 캡션, 다른 쪽, 같은 캡션을 가진 다른 표로 이동한 렌더 런을 거절했다. 좌우 읽기와 G125 우측 경고의 기대 개수도 유지됐다.
- 격리 HWND 러너의 `native_n006_ native_g125_nested_caption_ --test-threads=1`은 3개 통과했다. 두 형식의 네 방향에서 기존 메뉴의 승인·취소, 승인 전 원문 비표시, 정확한 결과와 원본 파일·리비전 불변을 확인했다. G125의 중첩 오른쪽 경고 탐색과 낡은 대상 거절도 두 형식에서 통과했다.
- 준비 엔진과 잠금 파일 해시를 영수증에 대조한 뒤 Windows 링크를 3GiB 이상에서 한 번씩 실행했다. 래퍼 재현은 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 table_projection::paper_boundary_tests -- --test-threads=1`이다. 작업트리의 `build/nr12-n006-vertical`에 실제 오프라인 캐시 실행 스크립트와 원시 로그를 보관했다.
- 읽기 외 편집, 모델 전송, 별도 한글 앱은 범위에 포함하지 않았다.
