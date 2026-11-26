# NR-12 N006 깊이 1 중첩 표의 왼쪽 캡션 읽기

기준은 `db0d2de8ec8e451c10ade7292ead28700a45d5b8`이다. 고정 엔진 `2d33cc40da36477e`의 `table_layout.rs`에서 왼쪽 캡션은 표를 오른쪽으로 옮겨 폭을 확보하고 기존 `layout_caption` 호출의 `CaptionOwner`와 부모 셀 컨텍스트를 공유한다. 따라서 로컬 읽기에서만 왼쪽 방향을 추가하고 동일 셀·문단·컨트롤, 단일 전체 텍스트 런 및 클립 경계를 그대로 검사한다. G125는 오른쪽 넘침만 수집한다.

- 래퍼 Windows 표적 `table_projection::paper_boundary_tests --test-threads=1`은 4개 통과했다. HWP/HWPX에서 왼쪽 한 줄과 기존 오른쪽 읽기, 읽은 뒤 동일 형식 재열기 및 원본 바이트 불변을 확인했다. 왼쪽 두 문단과 왼쪽 런의 절반이 잘리는 클립을 거절했다. 이웃 셀에 같은 캡션을 가진 실제 중첩 표를 추가한 뒤 원본 캡션의 렌더 런을 이웃으로 옮겨도 다른 표의 소유권을 얻지 못함을 검사했다. 기존 G125 오른쪽 경고도 대조했다.
- 격리 Windows 메뉴 러너의 `native_n006_ --test-threads=1`은 2개 통과했다. HWP/HWPX의 좌우 각각에서 마우스로 대상 셀을 선택하고 메뉴 1700의 취소·승인, 승인 전 캡션 원문 비표시, 정확한 결과, 리비전과 원본 파일 바이트 불변을 확인했다. 기존 중첩 셀 읽기·교체 사례도 실행했다.
- 메모리 3GiB 기준은 각 링크 직전에 확인했다. 오프라인 고정 캐시와 재현 스크립트, 로그는 격리 작업트리의 `build/nr12-n006-left`에 있다. 래퍼는 고정 엔진 준비 후 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 table_projection::paper_boundary_tests -- --test-threads=1`로 재현할 수 있다.
- 위·아래 캡션의 읽기, 캡션 편집, 별도 한글 앱과 모델 호출은 이 작업 범위에 포함하지 않았다.
