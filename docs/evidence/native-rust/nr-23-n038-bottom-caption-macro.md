# NR-23/N038 하단 캡션 업무 기록과 재생

기준 a239c796e 위의 비교 포트 후보 8ee2fdddd에서 이어간다. 업무 매크로 목록의 **아래쪽 캡션 기록·실행**은 현재 선택한 중첩 표의 하단 캡션에서 끝 ASCII 영문자 하나를 추가하거나 삭제한다. 정의에 기록이 없으면 값을 입력하고 승인한 편집과 스키마 28 기록을 한 트랜잭션으로 확정한다. 이미 기록이 있으면 별도의 로컬 검토에서 명시 승인한 뒤 재생한다. 리스트의 상단 캡션 버튼과 편집 메뉴의 일반 하단 명령은 기존 경로를 사용한다.

형식과 원문을 정확히 비교하고, 캡션 소유 주소·해석 서식·폭/간격·글줄·표 셀 격자와 좌표의 SHA-256을 검증한다. 같은 형식 사본을 열어 읽기 증거가 유지되는지 확인한 뒤 기존 N006 하단 편집으로 조판과 인접 내용을 검증한다. 승인 시 기존 탭·업무·파일·편집 리비전·TSF·보호 확인을 다시 거친다. 기록 게시 실패에는 기존 편집 체크포인트를 재사용한다. 외부 모델 호출 경로는 추가하지 않았다.

## Windows 검증

고정 256패치 엔진 2d33cc40da36477e의 오프라인 캐시에서 기존 독립 파일·도메인 표적을 한 번 연결해 실행했다.

- `n038-korean-probe.exe --exact korean_caption_recording_hwp_hwpx --nocapture` 1건 통과. HWP/HWPX 각각에서 하단 영문자 추가·삭제, 다른 형식·다른 방향·위조 비교 지문 거절, 게시 실패 후 인코딩 바이트와 Undo 보존, 별도 원본 재생, 동형식 저장·재열기, 셀 원문, 단일 Undo 및 원본 파일들의 바이트 불변을 확인했다. 상단 ASCII 및 한글 추가·삭제도 같은 실행에 포함된다. 로그는 `n038-bottom-macro-probe-final.log`다.
- 기존 Win32 테스트 크레이트에 `--test --emit=metadata`를 실행해 종료 코드 0을 확인했다. 로그는 `n038-bottom-macro-win32-type.log`다.
- #17 전용 실제 HWND 필터는 `--exact window::window_selection_read::tests::native_n038_records_and_replays_spaced_bottom_caption --include-ignored --test-threads=1 --nocapture`다. 제출한 테스트는 HWP/HWPX 파일 선택, 승인 취소, 늦은 파일 교체·업무 전환·폴더 보호, 실제 기록 잠금, 위조 지문, 정상 재생 및 Undo까지 수행하도록 구성했다. 이 후보에서는 GUI 링크와 HWND 실행을 하지 않았다. 기존 상단 필터는 `window::window_selection_read::tests::native_n038_records_and_replays_split_top_caption`이다.

로그 경로는 전용 작업트리의 `build/rhwp-wrap/nr23-g088-columns/` 아래다.

스키마 26은 기존 ASCII 기준과 후보에서 같은 입력으로 저장한 618바이트가 일치했다(SHA-256 `64b49727123bf8090776dba7e8149a7c622e417cb40590117087253cac732099`). 스키마 27은 8ee2fdddd 이전 앱 소스와 후보의 상단 ASCII·한글 기록 1,866바이트가 일치했다(SHA-256 `4d014fe5caae06b66031f0984acf85031b647b1a72efa10cdc7587a30f1b1f79`). 비교 로그는 `n038-bottom-legacy-bytes.log`다.
