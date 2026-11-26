# NR-26 1d38a1a85 Windows 통합 후속 검수

제품 1d38a1a8553f84c5ca2931646d34a47a693a7a29, 트리 910dc06c2d280ed78e4f4c6dd8ca0286811bec0f. Windows GNU Rust/Cargo 1.93.1. 소스 아카이브 SHA-256 c8700bc4d4d8ab8addf11c421e45f26e59494bd5a5eb0bc18b956fe1570af7b1, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 준비 엔진 2d33cc40da36477e 256패치, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

명령 공통부는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 출력 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 6e4c9d844c5e8a22f4e5dcaf905cd81cbca2705a6b4add3f51ddff64f281921f |
| --test native_r10_context_boundary | 0 | 1f902c2dcf29c282b9ad6855486e1d14e8c94e76a77294d1f4dfe82a606aa7ec |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 58816b5a9defa4f917784b3d607a09955f82a6f75623072cb546b596ff951aaf |

정적 검사에서 메뉴 enum ID 289개의 유일성을 확인했다. 메뉴 로그 SHA-256 d8802c0a1f3826fa4a315aa65610f0fe05cf0d643a311fcb705cd1441537434a. 1847 제목 첫 행 삭제와 1846 세로 병합 행 삭제의 등록·디스패치도 검사했다.

준비 엔진 캐시 rlib SHA-256 840bfaed9fb78a9336b0a43684fb80714ba87b5596a4633185f5d58d0edc73b4. 이 소스에서 별도로 컴파일한 래퍼 rlib SHA-256 e1e80731fb5310cb995204f838bef2b49383d9673828aba9557babe74898e547. 격리 앱 시험 EXE SHA-256 30586c70ec9342726dafc58fc42d586ded93ddc80461a0829c8d7a53fd823097.

작업 16의 링크 완료 확인에는 제품 1d38a1a8553f84c5ca2931646d34a47a693a7a29의 배포 영수증 SHA-256 fd3cc4ba437c92b30b2d8fab5a7bf864dd985841684f7bae51bba713e6139e73를 사용했다.

| 합성 실행 표적 | 결과 | stdout SHA-256 |
| --- | --- | --- |
| native_openai_n007_first_title_binary | PASS | d3722e390b56f875c8b00f51c97dc2b59ecd7d24296eadaa220549d6b1168658 |
| native_openai_n007_first_title_xml | PASS | 160690557c7ac8eb0e0be315df8e0510d012bea36a5e7666b3f083f58da4a0c0 |
| native_chat_pane_view_rejects_older_window_and_preserves_corruption | PASS | f13074fbbb3fc358c4ba07451c9c436a5ac133452a4c25a8d53cb7c64ee0cb21 |
| native_document_focus_view_preserves_both_formats_and_restarts | PASS | 4de397bd8f50c42d08233e64fff957bf07c33228f2d04c83fd61f93860623d70 |
| native_document_focus_view_keeps_workspace_views_and_pdf_separate | PASS | e0c05367717db86d0f6655b947e886ab71899b7f8e8349ae087a95551c556b4a |
| native_chat_pane_width_keyboard_mouse_and_restart | PASS | d3507ad923b572e85075e3a0384d9183519f33834edd94023d92adb8e00373b9 |
| native_g110_shift_line_edges_preserve_body_selection_and_sources | PASS | ca24772d1823bb9913cf88d3e4dcea6b907c69490769b0d080f0cd74d1a335fe |
| native_n038_records_and_replays_split_top_caption | PASS | 4c7eaa0a4cf53fe9d734120c1551b4f69e6da8529a6b1158103c7d515fe24ce4 |
| recovery_menu_discards_only_v3_target_with_unusable_companion | PASS | 16d28ba6f8da7a00219ee1b972d76a3683b98f399886fe6beb3d2c9fa889d50e |
| win32_menu_ids_match_only_genuine_menu_commands | PASS | 08859f936e009625176ea5cc34e9b8a36395ec8e78965784b3c2d3dca05d382a |

Win32 표적 합계 10 통과, 0 실패, 0 미실행. 원시 자료는 독립 작업트리의 build/task17/1d38a1a85 아래에 보관했다. check*/command.json 및 output.log는 Cargo 구성, r10-run-fresh의 명령과 approved-hwnd는 단일 Win32 앱 시험, compile-gate.jsonl은 가용 메모리와 경쟁 컴파일러·링커 확인 기록이다.

운영 배포·설치 GUI, 한글 2024, 실제 공급자 계정, 물리 입력·프린터는 미실행이다. R10은 타입 검사만 수행했다.

전체 추적 소스를 아카이브했다. 공유 storage.rs와 루트 RAG JSON 두 파일의 blob을 정확한 커밋과 대조했다. 휴대용 키트 영수증은 같은 제품, 엔진 준비 매니페스트와 잠금 파일의 출처 확인에 사용했다. 격리 시험 EXE는 별도 빌드로 한 번 링크했다. 경쟁 rustc가 종료되고 가용 메모리 4.365GiB를 확인한 뒤 시작해 링크 종료 코드 0을 기록했다.

1847은 HWP/HWPX의 실제 소유 창에서 합성 루프백 응답으로 빈 첫 제목 행 삭제의 승인을 확인했다. R08은 같은 폐기 프로필을 읽고 쓰는 두 프로세스의 오래된 보기 저장 거절 및 손상 값 보존, 집중 모드·폭 복원과 업무별 보기/PDF 분리를 확인했다. G110은 렌더 캐시를 통한 표시 줄 Shift+Home/End와 원본 보존을 확인했다. 스키마 26 캡션 레시피 기록·재생과, G091 양형식 v3 대상 폐기 시 다른 복구본과 원본을 보존하고 재시작에서도 이를 확인하는 합성 표적이 통과했다. 집중 모드/PDF 분리 시험은 D2Coding 미설치 경고와 함께 통과했다. PDF 글리프 품질은 이 시험의 판정 범위 밖이다.
