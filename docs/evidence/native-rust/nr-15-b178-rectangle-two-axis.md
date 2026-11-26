# NR-15 B178 본문 사각형 두 축 크기 변경

기준은 `5ba3e9efb995a4ed16b3f892270601eea11a766f`, 준비 엔진은 `2d33cc40da36477e`(256패치)다. `rhwp_wrap::Document::resize_body_rectangle(owner, expected, size)`는 기존 한 축 엔진 API를 공통 래퍼 트랜잭션에서 호출한다. 두 입력을 먼저 검증하고 두 번째 호출에는 첫 번째 호출 뒤의 예상 폭을 넘긴다. 결과 구역 모델에서 허용되는 차이는 대상의 폭·높이와 대응하는 현재 도형 폭·높이이며, 자원과 다른 구역도 대조한다.

합성 HWP·HWPX 표적은 직접 본문 사각형 하나의 9,000×6,000 → 10,000×7,000 HWPUNIT 변경을 확인한다. 잘못된 높이와 오래된 치수에서 원래 바이트, 같은 치수 요청에서 무변경, 저장·재열기에서 사각형 주소·전체 속성·앵커 문단과 다른 구역 문단, 체크포인트 두 방향에서 직렬화 바이트를 대조한다. 기존 폭 전용·높이 전용 및 회전·그룹·대칭 거절 검사도 같은 표적에 있다.

`cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 direct_rectangle_axis_preserves_owner_and_checkpoint_in_both_formats -- --test-threads=1`

고정 Windows 엔진 RLIB를 재사용한 단일 잡에서 표적 1건이 통과했고 실패는 없었다. RLIB SHA-256은 `4E551C6AE8BA8805064A74EAB8F8F3729EB3E00D999D15B7E5D794857B2CF406`이다. 전용 Windows 실행 스크립트와 로그는 `build/rhwp-wrap/nr15-b178-rectangle-5ba3e9efb/run.ps1` 및 같은 폴더의 `wrapper.log`다. 두 축 포트는 래퍼 수준이며 Win32 메뉴·미리보기와 앱 Undo 이력은 미실행이다.

## 정규 속성 연결 후보

기존 선택 사각형 속성에서 폭과 높이가 모두 다를 때만 두 축 명령을 호출한다. 편집 서비스는 기존 체크포인트 트랜잭션을 사용해 같은 페이지·주소의 표시 가능한 사각형이 요청한 치수인지 확인한 후 한 리비전과 Undo 항목 하나를 기록한다. 결과 확인이 실패하면 체크포인트를 복원한다. 한 축 변경과 매크로 경로는 유지했다.

격리 Win32 필터는 `window::window_table_caption_test::native_basic_rectangle_paints_owner_bounds_in_both_formats`이며 `--features native-isolated-desktop-tests`가 필요하다. 기존 폭·높이 단일 변경에 두 축 7,800×4,200 HWPUNIT, 탭 전환 중 승인 거절, 두 축 입력 중 높이 0의 무변경 거절을 추가했다. 양형식에서 조판 104×56 DIP, 좌표·소유자·본문 투영, 리비전 증가 한 번, Undo 1회 복원과 Redo, 같은 형식 사본 재열기 및 입력 파일 바이트를 대조한다.

기존 Windows 의존성으로 정규 앱과 격리 테스트의 `rustc --emit metadata`가 통과했다. 로그는 같은 무시 경로의 `product/windows-type.log`에 있다. 실제 Win32 링크·실행은 통합 배치 대기다.
