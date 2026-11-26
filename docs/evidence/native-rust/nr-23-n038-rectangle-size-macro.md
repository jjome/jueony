# NR-23/N038 사각형 두 축 업무 기록

기준은 `6c5bb4cde`다. 기존 업무 매크로의 사각형 크기 입력은 변경한 축 수에 따라 기존 스키마 13 또는 두 축 전용 스키마 29 기록을 만들고, 검토 창에는 실제 변경하는 치수를 표시한다. 재생은 기록된 종류를 읽은 뒤 기존 목록에서 별도 승인을 받는다. 수동 P 편집과 AI 마스킹의 한 축 경로는 기존 포트를 사용한다.

두 축 기록은 한 구역 문서 첫 쪽에서 직접 선택한 비회전 본문 Rectangle 한 개만 받는다. 두 치수가 모두 달라야 한다. 형식, 소유 주소, 이전 크기와 전체 동형식 인코딩의 SHA-256을 비교해 서식이나 배치가 바뀐 후보를 거절한다. 경로와 파일 ID는 영속 기록에 넣지 않는다. 승인에서는 기존 파일 바인딩, 업무 리비전, 정의, 탭·선택·편집 리비전과 TSF·보호를 다시 확인한다. B178의 양축 setter와 같은 편집·게시 트랜잭션을 사용한다.

경량 표적은 `manual_rectangle_size`의 `n038_rectangle_two_axes_record_and_replay_hwp_hwpx`다. 격리 HWND 후속 필터는 `--exact window::window_form_copy_test::native_rectangle_size_macro_records_and_replays_both_formats --include-ignored --test-threads=1 --nocapture`이며, GUI 링크는 시작하지 않았다.

## 검증

Windows GNU Rust 1.93.1에서 고정 엔진 2d33cc40da36477e(256패치)의 기존 오프라인 캐시를 읽기 전용으로 사용했다. 전용 작업트리에서 래퍼·앱 라이브러리와 독립 도메인 표적만 순차 컴파일했다.

첫 실행은 합성 문서의 기존 강제 쪽 나눔 때문에 잘못 도입한 한 쪽 제한에 걸렸다. 한 구역의 첫 쪽 사각형과 B178의 비대상 조판 조건을 유지하면서 그 제한을 제거했다. 다시 실행한 `n038-rectangle-size.exe --exact n038_rectangle_two_axes_record_and_replay_hwp_hwpx --nocapture`는 종료 0, 1건 통과, 실패 0건이었다. HWP/HWPX에서 각각 한 축 기록 호환, 별도 동형식 사본 재생, 잘못된 형식·오래된 승인 거절, 출판 실패 후 원본 문서와 기록의 전체 바이트 및 Undo 보존, 정상 저장 재열기와 두 번째 쪽의 조판·개체 위치/채움/선·한 번 Undo를 확인했다. 스키마 29 기록을 추가한 파일에 기존 스키마 13 항목이 같은 값으로 남는 것도 확인했다.

로그는 전용 작업트리의 `build/rhwp-wrap/nr23-g088-columns/n038-rectangle-size-test-final.log`에 있다.
Win32 테스트 크레이트는 `--test --emit=metadata` 종료 코드 0이다. 로그는 `n038-rectangle-size-win32-type.log`다. 실제 HWND 모달 동작은 후속 격리 링크에서 확인해야 한다.
