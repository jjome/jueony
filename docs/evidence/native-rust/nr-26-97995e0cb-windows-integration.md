# NR-26 97995e0cb Windows 통합 후속 검수

제품 97995e0cba72c704dedbed7620791b698c6dd68d, 트리 f1a7191f0b3c8bcfcc73a119064e375bdcd78880. Windows GNU Rust/Cargo 1.93.1. 소스 아카이브 SHA-256 d40b31838e5483c6d4508daf291e9b5776b7a45e8045bf07c65c66debd5ef55c, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 준비 엔진 2d33cc40da36477e 256패치, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

명령 공통부는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 출력 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 31624cce88f5202a80f79395dcce8b20c2bb562a88816d6377fcc0a786fdf0b3 |
| --test native_r10_context_boundary | 0 | 6bb4d556d0a9dcda1962b3e6596cd198b85af036c93de44e68f0cc9416a775ae |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 45a23e26e25cba520ab262ff47a2cb32148f02df4a1c9c7046f299734f4fc13c |

정적 검사에서 메뉴 enum ID 287개의 유일성을 확인했다. 메뉴 로그 SHA-256 3ad48d349aa4313463060ef5530b1294da0a34371af39bcd000c297d69f76f07. 1846은 별도 후보 범위다.

준비 엔진 캐시 rlib SHA-256 840bfaed9fb78a9336b0a43684fb80714ba87b5596a4633185f5d58d0edc73b4. 이 소스에서 별도로 컴파일한 래퍼 rlib SHA-256 26d0e60f8df8838dfb0a9bf62a1338a43a99d91f2839503f7c16530a301188d1. 격리 앱 시험 EXE SHA-256 f02953d9b13de3de50aaffeaa22dfde7c8416833801ca677011d494339d945a4.

작업 16의 링크 완료 확인에는 제품 8db0b589362496b9eae97a7b0ee965a94c011db1의 배포 영수증 SHA-256 c449c8c3ebbcd971ef00dd1eb6365162e9ef57fcaa45167864e72b16a8490a44를 사용했다.

| 합성 실행 표적 | 결과 | stdout SHA-256 |
| --- | --- | --- |
| native_g098_vertical_rows_dispatch_and_round_trip | PASS | 48928db6f6100877a4f83eb0d5142ee8bbd791031b4f46e64256289aa7d73fa8 |
| footnote_view_win32_preserves_directed_selection_and_caret_after_restart | PASS | 0e6b7d92c948980430368dfbcacf3b312b0c64137a8448adb8dccb7bdeded5e8 |
| master_line_institution_slot_is_local_and_preserves_fixed_recording | PASS | 4684dc12ecc339ae4fc806b868132243f21274d57f807c7e2232e18bc2a9992b |
| native_g110_shift_line_edges_preserve_body_selection_and_sources | PASS | eeb9dba97627c2d7f8295b134783e654ba316c1578e67cbe50132ccf984fe17c |
| native_f3_up_down_extends_only_proven_body_lines_in_both_formats | PASS | 423f46cb7149a03ef8262351e3f2dc82d3f6d18bae4ee06bba1528202b8d019b |
| native_f3_and_ctrl_delete_respect_body_section_boundaries | PASS | a4c4615b6e487e07a2264210ef95a193473bd9b7e4d6fc1d3678e71335b9826e |
| native_document_tabs_isolate_document_state | PASS | f686bc7c8881b5b9c963ad0abafcff5c6eb4cd07da73c5cb0ac43c40526998b6 |
| win32_menu_ids_match_only_genuine_menu_commands | PASS | 60b8487bf1f100ec3c04f6ec13df8e5885ee757d8c36d32e02540c9ca78dd572 |
| g039_nested_cell_follows_its_paragraph_style_definition_in_both_formats | PASS | f9a3fa55d614a73803a72a3ab698c99b84236ce0dde8292a60b31844f5519434 |

합계 9 통과, 0 실패, 0 미실행. 원시 자료는 독립 작업트리의 build/task17/97995e0cb 아래에 보관했다. check*/command.json 및 output.log는 Cargo 구성, r10-run-fresh의 명령과 approved-hwnd는 단일 Win32 앱 시험, g039-wrapper-probe는 래퍼 표적, compile-gate.jsonl은 메모리와 경쟁 링크 확인 기록이다.

운영 배포·설치 GUI, 한글 2024, 실제 공급자 계정, 물리 입력·프린터는 미실행이다. R10은 타입 검사 범위다.

G098은 HWP/HWPX에서 세로 병합 행의 역삭제, 인접 구조, 동형식 재열기와 Undo/Redo, 보호된 병합 이웃의 무편집 거절을 확인했다. G110은 양형식의 여러 쪽과 감긴 한글·이모지 표시 줄에서 Shift+Home/End의 선택 방향, 문서 원본 보존, 셀 소유 범위를 확인했다. Ctrl+T는 별도 탭 회귀의 HWND 키 경로에서 확인했다. G039는 엔진 경계에서 양형식 중첩 셀의 문단 스타일 정의 전파를 검증했다. 래퍼 단독 시험 EXE SHA-256 8e651c8078138f0c97a389934c9a3cb459076e1988f966a6309c2de4c5423051.
