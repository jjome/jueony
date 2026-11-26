# NR-26 035377f54 Windows 통합 후속 검수

제품 035377f54c8a857992cfcb07060d5c0ed75fd1b6, 트리 77cb91b8b352f2144d81d3f9675bb4a8bbbf12ae. Windows GNU Rust/Cargo 1.93.1. 소스 아카이브 SHA-256 aaaabf3d4096b4db21186b3ab119d30bd3dcb58a94227ed63f17eb7ed88698a7, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 준비 엔진 2d33cc40da36477e 256패치, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

명령 공통부는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 출력 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 365c5d8811561bdbf9e28ab84d9f1fe9723a4859409d632cdf40e51cffe8923f |
| --test native_r10_context_boundary | 0 | 67b82d72f419a3ebf69747dd14ec19b241529aae1c123f3f2a89c02f63cbfc2e |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 3573bcf2989d62b264f170333a74beae29ebad2d7da3aac3a6eba74bc45f6c3c |

정적 검사에서 메뉴 enum ID 290개의 유일성을 확인했다. 메뉴 로그 SHA-256 035c891fce2bce55462ddf021e3736a59bfac996c44696087e9e60bbdd2eda55. 1848 맨 위 빈 반복 제목 행 삽입의 등록·디스패치도 검사했다.

준비 엔진 캐시 rlib SHA-256 840bfaed9fb78a9336b0a43684fb80714ba87b5596a4633185f5d58d0edc73b4. 이 소스에서 별도로 컴파일한 래퍼 rlib SHA-256 c25badd9044e61c4bf5a9e4d57f95c9d399136ef83c5f0ca6e1f646e1c5984b5. 격리 앱 시험 EXE SHA-256 81f095f48cf2b44ee9d9888f16350b9c7e2a74008d275530b08685929b22bfe8.

작업 16의 링크 완료 확인에는 제품 035377f54c8a857992cfcb07060d5c0ed75fd1b6의 배포 영수증 SHA-256 ed052fa94959ce8203ecdfed5027e0079bdbde159831469874dccafe6e3efd81를 사용했다.

| 합성 실행 표적 | 결과 | stdout SHA-256 |
| --- | --- | --- |
| native_n006_edits_positioned_caption_after_approval | PASS | 235e6a66acb3c23ee466d2752fc23783b683016d62c768d428846452276cd6f2 |
| native_openai_n007_prepend_title_binary | PASS | b11f20afab2f5299c901387b46d6e506631a321a59b87cb3392a7ffeb83b3ddb |
| native_openai_n007_prepend_title_xml | PASS | 93f5f282eafd3909d01e0399b044cd356d593db6394f34e2f6bfda651c876b77 |
| native_g110_shift_line_edges_preserve_body_selection_and_sources | PASS | 6e4e359934e7eef9242c56b192159d7db8a8db6c247cd865d695706e5f1807cb |

최초 Win32 표적 4건 통과, 0 실패. 아래 복구·Agent·보기 설정을 포함한 전체 Win32 표적은 11건 통과, 0 실패다. 원시 자료는 독립 작업트리의 build/task17/035377f54 아래에 보관했다. check*/command.json 및 output.log는 Cargo 구성, r10-run-fresh의 명령과 approved-hwnd는 단일 Win32 앱 시험, compile-gate.jsonl은 가용 메모리와 경쟁 컴파일러·링커 확인 기록이다.

운영 배포·설치 GUI, 한글 2024, 실제 공급자 계정, 물리 입력·프린터는 미실행이다. 독립 R10 시험 크레이트는 타입 검사까지만 수행했다.

공유 저장 모듈, 루트 RAG 시료, N006·1848·G110 관련 코드의 Git blob을 고정 커밋과 대조했다. 원시 목록 source-files.json SHA-256 eaf8066b9f5706138b3e77a853be0b081c946407f7e6ad7f59808aa9dcf12510.

| 소스 파일 | Git blob | SHA-256 |
| --- | --- | --- |
| apps/editor/src-tauri/src/storage.rs | 446e17d9218cc55ac5c4b72c910f50b4cd694b3e | 393cb303231dd44d7d6aac7deb852d62af6aebb183aff7dd9bafc949eb40ef19 |
| fixtures/rag-evaluation/manifest.json | 4a973b4f70b4c4a70b7a3fc48ac2da362ca806e2 | 45a29149ef3620674588e018868319df61caa4a9b202cb7922f3ecde01c94fb0 |
| fixtures/rag-evaluation/evaluation-cases.json | 298cd9afd50623e21269520d4141c273980116dc | 2628da58dacb575977f5820dddf7ed090a06b1adb7a6bebb4894434098f85468 |
| apps/editor-native/src/document_menu.rs | 82248b7f3170659e25cefaf09fb287b85f4904b8 | 8bc2590a35e8d36a9c84888572b011a5d8627855a9de8346ca37a9baf70a4c0a |
| apps/editor-native/src/window.rs | f76aa00a0db4e5a5e539752735678588a80a827a | b6924a2809c13a097bdac26e2fd2894671c933749a321142cbf68d7366e69723 |
| apps/editor-native/src/window_agent_simple_row_wire_test.rs | b21420d414d987351bafbb87e82f96243681fa58 | aaf9876cf96a7e8407d0ba5b6622aa9c5bd290ed7aed6258e8983c58c987d2ed |
| apps/editor-native/src/window_selection_read.rs | 2075a65ff858eeea8c95093d7df75261ceb5e6e4 | 4f8f758dea28d18ec4eed498cdfe2cd517598d2ffac823e58cb4d37305526564 |
| apps/editor-native/src/window_word_delete_test.rs | 88fb790d1619db56933dc0103be103431e5679e9 | df62e47ea0ff9170febaffc1d05790275b8db62674b49e54f9e34660b1681eb0 |
| engine/rhwp-wrap/src/rhwp/body_line_range.rs | 5c44b8df8a9598fc036b7bbb8b4a6d98801bd9e2 | 4cec9713fe0b30695a58226dbae61e3287e3f1004348480015913e1759f72d4c |
| engine/rhwp-wrap/src/rhwp/table_rows.rs | 6d9abbe79278653b70805de1070e559da21595c9 | ef957dd23f976b59a55f2cec2532ba3ab5930003e3caf04a4b03ed628a123bac |
| engine/rhwp-wrap/src/rhwp/table_projection.rs | 177cbdf17a027afe614b8df78617743d337c3d68 | 434c21cbfe8ab4fc3bef3e252551abf518d865958361dbd8468cc3bbca18ab3a |

1848은 표시 항목과 ID 등록부터 InsertFirstRepeatedTitleRow 작업 연결까지 확인했다. 작업 16의 동일 제품 휴대용 릴리스 영수증을 대조한 뒤, 가용 4.494GiB와 경쟁 컴파일러·링커 부재를 확인해 격리 앱을 한 번 링크했다. 네 필터가 모두 종료 코드 0이었다. N006은 HWP/HWPX 한글 끝 캡션의 승인과 동형식 재열기, 1848은 두 형식의 빈 반복 제목 첫 행 삽입과 원복, G110은 렌더 캐시의 표시 줄 끝 캐럿과 선택을 검증했다. 앞선 후보 결과는 합산하지 않았다.

## 추가 합성 복구 회귀

같은 격리 EXE를 그대로 사용했다. 각 필터는 고유 폐기 TEMP/TMP/APPDATA/LOCALAPPDATA에서 --exact --include-ignored --test-threads=1 --nocapture로 실행했다. 대상 폐기와 저장 이력 재시작을 먼저 통과시킨 뒤, named private desktop 및 합성 프로필 마커를 검사하는 강제 종료 표적을 한 번만 실행했다. 강제 종료는 하니스가 시작한 writer PID에 한정하며 입력 데스크톱은 전환하지 않는다. HWP·HWPX에서 복구 타이머 게시, 원본 보호, 다른 업무 분리, 별도 복원 프로세스와 사본 재열기를 확인했다.

| 표적 | 종료 | stdout SHA-256 | stderr SHA-256 |
| --- | ---: | --- | --- |
| recovery_menu_discards_only_v3_target_with_unusable_companion | 0 | 165ffddf4eb632d4408e4efa947df0ed5c14e507eda8f49b64b64109aa7403d3 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| saved_history_restart_starts_empty_in_both_formats | 0 | d35b5be410aee8f468a9a9eea61b799dcbe53074bd3f90d1b027b71a22e11bfb | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| forced_editor_exit_restores_both_native_formats | 0 | 86d3b62634fbae1c3ac2718ad9e959b0ba85f4153380eff3a413d3baf1c84fe0 | 483dec65e1979b3aaf839de5f0141379791fa6f4f3101e2bfab87546ccacde2a |

## R00 합성 승인·영수증·채팅 회귀

동일한 격리 EXE의 지문을 다시 대조했다. 표적마다 고유 폐기 TEMP/TMP/APPDATA/LOCALAPPDATA를 두고 전용 Win32 데스크톱에서 개별 실행했다. 영수증 시험은 코드에서 합성 문서와 메모리 채널을 사용하며 로컬 검토를 직접 호출한다. 응답 이력 시험은 폐기 업무 저장소, synthetic-only 키 객체 및 SyntheticPort 채널을 사용한다. 운영 자격증명 읽기·저장, HTTP 요청, 정규 설치와 추가 링크는 없었다.

영수증 시험은 HWP/HWPX 각각에서 단일·묶음 승인이 개정을 한 번만 만들고 같은 승인 메시지 재방송이 재적용되지 않음을 확인했다. 무효 묶음과 승인 뒤 파일 잠금은 기록이나 편집 없이 거절됐다. Undo/Redo, 실제 저장·재열기 및 새 선택 범위를 확인했다. 응답 이력 시험은 별도 저장 확인의 취소와 승인, 업무 또는 채팅 전환 뒤 오래된 응답 거절, 인접 채팅과 업무의 무변경 및 승인된 채팅의 메시지 두 개를 검증했다. 승인 편집과 Git 커밋의 일치 및 실제 제공자 전송은 이번 두 표적으로 검증하지 않았다.

| 표적 | 종료 | stdout SHA-256 |
| --- | ---: | --- |
| native_agent_receipt_history_and_save | 0 | 74e1dd502b7f1b7308237df98b215d5123e284e632b8cc6eb87e00db0ba62462 |
| native_response_history_requires_separate_save_confirmation | 0 | b63e63602c02ba7471e05fce578823dd2a82138544aa8b6e1420da2d7a5bef4b |

## R00 Excel 인용 승인과 로컬 Git 기록

같은 격리 EXE의 정확한 표적 하나를 고유 폐기 프로필과 전용 데스크톱에서 실행했다. 소스에서 임시 업무 Git, 메모리의 synthetic-only 키 및 SyntheticPort를 확인했다. 승인된 테스트 전송은 127.0.0.1 WinHTTP override를 사용하며 프록시와 리디렉션은 비활성이다. override가 없는 이 표적은 등록된 합성 채널로 처리된다. 응답을 확인한 뒤 로컬 서버 join과 작업자 완료를 기다리고, 각 사례에서 남은 승인이나 요청이 없는지 검사한다.

HWP/HWPX 각각에서 요청·전송·편집 취소, 늦은 자료 교체·분리, 적용의 6개 시나리오를 확인했다. 취소와 거절에서는 기준 Git 버전과 원본을 보존했다. 승인 후 Git에서 적용 전 ABCD와 적용 후 REVIEWED 바이트를 따로 읽어 문서로 재열었다. 명시 저장은 별도 Git 버전을 추가했으며 저장 파일과 Git 바이트가 일치했다. Undo는 본문을 ABCD로 복원했고 합성 XLSX 원문은 유지됐다. 운영 계정·외부 네트워크·설치·추가 링크는 사용하지 않았다.
표적 native_openai_excel_citation_rewrite_menu 종료 0. stdout SHA-256 78870461f8a56bc9bbb8b6634e6bca789eaf4223fda243f0976c6be0f913c4d5, stderr SHA-256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855.

## R00 보기 설정 저장·재시작

기존 시험 EXE의 절대 경로는 C:/Users/jjome/.codex/worktrees/21d7/jueony/build/task17/035377f54/r10-run-fresh/isolated-app-tests.exe, 재대조한 SHA-256은 81f095f48cf2b44ee9d9888f16350b9c7e2a74008d275530b08685929b22bfe8이다. 고유 폐기 프로필과 Win32 전용 데스크톱에서 채팅 창 폭의 키보드·마우스 조절, 저장과 새 프로세스 복원을 한 번 검증했다. 새 빌드·링크와 외부 전송은 없었다.
표적 native_chat_pane_width_keyboard_mouse_and_restart 종료 0. stdout SHA-256 29d3e7ce1d7d4d23a31130b98cc2b7bf79d901b2766d2eacc592030dbcebd96f, stderr SHA-256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855.
