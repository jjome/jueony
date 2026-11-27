# NR-18 N016 셀 미주 읽기 사이의 동일 바이트 원본 교체

읽기 요청은 메뉴·셀·미주 좌표 두 클릭 사이에 tab, version, page, workspace revision, story_fingerprint를 다시 확인한다. DocumentViewBinding::story_fingerprint → Preview::view_source → Host::view_source → FileBinding::view_source는 일반 저장과 같은 DocumentFile::read_bound를 쓴다. check_bound_contents는 SHA256과 Win32 FileIdInfo의 볼륨 일련번호 및 128비트 ID를 포함한 FileFingerprint 전체를 대조하고 BoundDocumentSourceConflict::Changed를 FileError::ExternalChange로 전달한다. 그러므로 열린 문서를 다른 파일 엔트리로 교체하면 바이트가 같아도 읽기 요청은 기존 계약으로 거절된다. 제품 검사를 중복 추가하지 않았다.

두 형식의 기존 HWND exact에서 첫 클릭 후 원본을 별도 이름으로 옮기고 원래 경로에 같은 바이트를 새로 쓴다. 실제 미주를 클릭하기 전에 현재 바인딩에서 ExternalChange를 확인하고, 클릭 뒤 읽기 모달 없음, notice, 문서 버전·문단·캐럿·선택 앵커 동일, dirty 없음, 양쪽 파일 바이트 보존을 단언한다. 원래 파일 엔트리를 다시 제자리에 놓아 바인딩이 복구되는 것을 확인하고 기존 다른 바이트 교체 검사도 유지한다. 입력은 래퍼에서 생성한 HWP/HWPX 폐기 시료다.

55차 46643f79의 viewport/SendMessageW 보정이 이 토픽에는 없음을 확인하여 한 번 적용했다. 원래 55차 및 읽기 ref는 그대로다. 정확 필터 window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources. Windows Rust 구문 및 git diff --check는 종료 0. 신규 Cargo·링크·실제 HWND는 실행하지 않았다. 이 검수는 이미 열린 파일의 두 클릭 사이에 한정되며, 별도 선택 복원이나 프로세스 재시작 후의 파일 신원 비교와는 독립이다.
