# NR-26 76차 Windows 검수

작업 저장소의 `build/nr26/preserved-batch76-verification`에 검증 파일 49개를 지문 대조 후 보관했다. 이번 검수는 기존 제품 동작을 유지하며 새 형제 누름틀 시험 후보를 보류한다.

승인 코드 `7e481e0372187ab00b1682d76390688f5b6c9315`, 검수 소스 `1345076e84eabbbd349e8f48cc56e9864983307b`, 트리 `4627a9f61e12550030cf7474db7bd6c96e93e16f`. 공식 rhwp 257패치 `ccf528d99a449241`, Windows GNU release, locked/offline/jobs 1. 75차 캐시의 전용 사본을 사용했다. 재사용한 격리 빌드 플래그는 `native-isolated-desktop-tests,model-loopback-tests`이며 이번 세 표적은 합성 누름틀의 로컬 읽기 시험이다.

일반·격리 전체 타깃 타입 검사와 격리 앱 링크 모두 0. 최초 실행기는 샌드박스에서 엔진 접합점 생성이 거절돼 Cargo 시작 전에 종료 1. 추출 소스와 복사 캐시를 그대로 사용해 승인된 실행 환경에서 이어갔다.

| 정확 필터 접미 이름 | 종료 |
| --- | ---: |
| `n016_depth_two_sibling_fields_have_distinct_read_only_frame_owners` | 101 |
| `native_deep_input_field_boundary_survives_restart` | 0 |
| `native_root_cell_input_field_view_reopens_in_both_formats` | 0 |

각 표적에는 부모·자식의 1건 실행 기록이 있다. 새 시험은 75차에 실패했던 소유 경로 조회를 넘겨 실제 HWP 프레임의 31번 누름틀을 검사했다. 최초 실패는 `src/window_cell_input_field_test.rs:219`의 프레임 텍스트 단언이다. 기대값은 `가😀나다`, 관측값은 빈 문자열이었다. 자식과 부모 모두 101이며, 이 표적의 HWPX 단계는 미도달이다. 기존 재시작 및 직접 셀 대조는 통과했다.

원시 경로 `build/nr26/batch76`. `results.json`에는 정확한 전체 등록명·명령·종료 코드·출력 지문이 있다. 합성 입력 사본 8개 및 75차 원시 증거와 기존 ZIP을 포함한 보존 파일 17개의 SHA-256이 실행 전후 일치했다.

| 증거 | SHA-256 |
| --- | --- |
| 소스 아카이브 | `92d61425be3ccd114ce9f3f93c2b05d6a8563f561e613691112a6723173a49a2` |
| 격리 앱 EXE | `7f297de8756c60e51a913effe035b0cf55f6422d51cd83794abf854682afc7a4` |
| 결과 JSON | `dc65659ff6141a7efab1149c95de6909d2e60e621acf63a28a4e9af7565e9507` |
| 새 N016 시험 실패 stderr | `3d78a78568eb3e60795c7196568aa7cfbeb9993a52ed948cd6e3cf77efbdb482` |
