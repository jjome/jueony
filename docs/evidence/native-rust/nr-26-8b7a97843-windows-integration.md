# NR-26 R08·R10·G110 Windows 통합 후속 검수

Windows GNU Rust/Cargo 1.93.1과 잠긴 오프라인 의존성 캐시를 사용했다. 엔진 2d33cc40da36477e 256패치, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539, Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7를 대조했다.

## a27738163 타입 검사

제품 a2773816369b8d152d2d142cb59dd8d7c8bd339e, 트리 30c200390ca377b89db5aed23736c339fc34dc66, 전체 소스 아카이브 SHA-256 0916db25da8e9b566c52b0a0e287c3fd838904e45f63f0c12b0eea5124fbf9a8. 소스 파일 Git blob과 SHA-256 대조 목록의 지문은 6f1292bcd6ff165d3f30ce5e454622ef215a2d1112cda872e9121610ffcad328이다. 공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 4fdf309cfeae6afb6ff0b11a18db531dfaf185828a9e2d8946d7f8e884b781d2 |
| --test native_r10_context_boundary | 0 | ee98bf7bd40f8d2709eef333a6706caee0c4cff23525e2607e9d4ca0ff0d920e |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 1509ff0b60235306eaf0930f2e56be226ac037b6cf2f67c2bedf50a514bd784a |

이 기준에서는 별도 테스트 앱을 링크하거나 실행하지 않았다.

## 8b7a97843 단일 격리 Win32 실행

제품 8b7a978437b394edfd3fea2e1586a517da030b65, 트리 baa99c029e74a691630ead926096cb0196b84fc1, 전체 소스 아카이브 SHA-256 428ff53b2c947ca70a6cc20980ee3609b9a8ab7d272f8fb31d247332ee8d84bc. 소스 파일 대조 목록 SHA-256 a2d142ff0bacb4d662f0e792ee835f166d2d0f87f19f9c6b22284ff4bc7bfa0f. #12의 링크·실행 종료를 확인한 뒤 준비 엔진 캐시와 잠긴 의존성을 재사용했다. 변경된 래퍼는 이 소스에서 다시 컴파일했다.

- 래퍼 rlib SHA-256 1e813d7d3ae5e1520803374519785507a25a85540b4926953096a347c9370cc0
- 격리 앱 EXE SHA-256 2e0fb83897bd22068fb6d7032e41a470a0e073c361123f9340b1b077957e6e36
- 격리 앱 컴파일 로그 SHA-256 e8732a32ec21a92eeab09461d2eb3185249178875a1a2b052fabe2a46bdea966

| 정확 실행 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_chat_pane_width_stale_drag_reproduction | PASS | cc2b8d009e5303ac62bfe767c21ab3bdda2ae43af5024e19498392a037ca7507 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_chat_pane_width_keyboard_mouse_and_restart | PASS | 3d5b2702ae9a514f4b97ecd69cae849a9bd6908a3381886e8729220dd3c85529 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_rewrite_wire_integration | PASS | ef1a683a7e4e7187a6b0b9c4ec13c82e7840938d6b0bacac47927048ff836059 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_shift_line_edges_preserve_body_selection_and_sources | PASS | 7e2d6cb22688e64c59c6ff0416ebab66eb86a03a76b90381920c4d268ce15f2c | 2c64f33cb12a7a183568798e269cb5f15a55bcab64b286f1baefa66d0b18632c |

원시 명령, 로그와 지문은 작업트리의 build/task17/a27738163 및 build/task17/8b7a97843에 있다. Win32는 각각 고유 폐기 프로필과 비활성 전용 데스크톱으로 실행했다. 합성 OpenAI 요청은 localhost 테스트 포트에 한정했다. 운영 설치, 사용자 프로필, 실제 공급자, 물리 입력·인쇄와 별도 R10 실행 파일은 이번 범위 밖이다.

격리 앱 빌드는 가용 4.654GiB, 경쟁 컴파일러·링커 0개에서 시작했고 링크 종료 코드는 0이었다. R08의 늦은 드래그는 창의 430을 유지하고 먼저 게시된 저장 폭 310을 보존했다. 키보드·마우스 폭 저장과 새 프로세스 복원도 통과했다. R10은 기존 OpenAI 본문 재작성 메뉴의 합성 요청과 로컬 승인 경로를 실행했다. G110은 HWP·HWPX의 표시 줄 끝 캐럿, 이어 누른 End 및 같은 줄 Home, 포인터·TSF·탭·편집에 따른 캐시 무효화를 확인했다.

R10 루프백 표적은 테스트용 클라이언트로 같은 `ModelJob::spawn_tool_rewrite_with` 포트를 호출한다. 운영 클라이언트를 선택하는 분기는 일반 앱 타입 검사에 포함했다. G110 표적은 한 구역 일반 본문에서 `Ctrl+Shift+Home/End` 선택을 양형식에서 함께 검사했다.

## 8b7a97843 추가 회귀

동일 EXE SHA-256 2e0fb83897bd22068fb6d7032e41a470a0e073c361123f9340b1b077957e6e36을 다시 확인했다. 각 표적을 고유 TEMP/TMP/APPDATA/LOCALAPPDATA와 전용 데스크톱으로 분리하고 --exact --include-ignored --test-threads=1 --nocapture로 실행했다. 합성 Agent는 로컬 루프백을 사용했다. 새 빌드·링크 없이 6개 최상위 표적이 모두 종료 0이었다. 기존 4개와 합쳐 이 정확한 제품의 누적 10개이며, 035377f54의 11개를 합산하지 않았다.

v3 폐기는 대상 외 복구본과 원본을 보존했고, 저장 이력은 두 형식 모두 새 프로세스에서 비어 있었다. G086은 후보 요청 제한과 오래된 대상 거절, 최종 한 번 적용을 검사했다. 1846 두 형식에서 합성 세로 병합 행 역삭제의 승인·거절·원복 경계를, N038에서 분할 캡션의 스키마 26 기록·재생 및 보호를 확인했다. 실제 자격증명, 외부 전송, 설치, 강제 종료 복구 전체 회귀는 이번 범위 밖이다.

| 표적 | 종료 | stdout SHA-256 | stderr SHA-256 |
| --- | ---: | --- | --- |
| native_agent_candidate_menu_bounded_calls | 0 | 9154e469607f42e117e2715848d70ad37991de9ce5fa3cf1683120817fd0ac56 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_n038_records_and_replays_split_top_caption | 0 | 283492846030c400991aabb0920424cc20f1784ef3e50f0d8c25d1ca5af4cc3b | c85faf41b8e4704fff86b8dfa4bc96e00418eaf281005851575cca8162dfe250 |
| native_openai_n007_vertical_reverse_binary | 0 | b545eda2cb51373741a3fb109fbe0d702b45db7634f59e02fe6dfe3fea989681 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_vertical_reverse_xml | 0 | a9e0abaa8f53dc8445b308c72233d7aafeb451e7d68e8c79d509922fbbd3f277 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| recovery_menu_discards_only_v3_target_with_unusable_companion | 0 | 2ed850f0f9a7708e7dfb04639423e2e67f3568999b496c7921be9060634c9d67 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| saved_history_restart_starts_empty_in_both_formats | 0 | 7eb28adbe2f516f1c9502543268561877e5e45f3af4dd212bdb692a198df6826 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
