# NR-26 18차 257패치 Windows 통합 검수

고정 로컬 main 9a43f6d253f793d3204b8a73559244b86a5459cf 위에 57ab0c677, 506536ecf, 2cffb4317을 순서대로 적용했다. 마지막 적용의 충돌은 보호 미리보기 근거 문서 한 곳이었고 양쪽의 래퍼·메타데이터·HWND 시험 준비 기록을 보존했다. 제품·시험 코드는 자동 병합됐다. 고정 후보 0c2f5cfb0922c3a7605883094890e9b90c473b91, 트리 6f24bcc76556889747d0f35d8f17647e4e7886d1이다. git diff --check를 통과했다.

전용 경로 build/nr26/batch18의 product.tar SHA-256은 eb6e554967cd12226d8fc07146087155beaa8856871a4262439b7897d249e3ea다. 제품 공식 257패치 rhwp source ID ccf528d99a449241, 고정 upstream 1a76570e833917d15817415a53c09ad61ab3203f와 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 확인했다. 15차 대비 엔진 패치·공식 Prepare 스크립트·Cargo.lock이 일치한다. 17차 G039 시험 드라이버의 바이트가 같다.

MenuCommand의 명시값과 자동 증가값을 대조한 결과 294개 중복 0개다. G039는 17차의 합성 source.hwp 및 source.hwpx만 읽기 전용으로 복사해 JUEONY_G039_SYNTHETIC_FIXTURES에 지정한다. SHA-256은 각각 921a959e5bd9816eed80c67f18c8316c32f3001bd5f0eeea303511dfab13573c, 047f0039f89e5cd048cb9896517b527ab828d4186dcf2f068275f25edc8d2ca0이다.

## 동일 후보의 타입과 격리 실행

Windows GNU release cargo check --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native와 같은 명령에 --tests --features native-isolated-desktop-tests,model-loopback-tests를 더한 구성은 모두 종료 코드 0. 엔진·래퍼·앱 opt-level 0, debug 0, LTO 비활성, 링커 1스레드, 저우선순위로 같은 257 Cargo 프로필에서 cargo test --no-run과 --list를 각각 종료 코드 0으로 완료했다. 링크 시작 물리 메모리 3,216,125,952바이트, 커밋 여유 31,740,145,664바이트, 경합 컴파일러 0개다. Cargo 영수증은 rhwp fresh, 래퍼·앱 라이브러리·앱 시험 바이너리 재생성을 기록했다.

등록 836개 중 아래 11개를 모듈 경로까지 확정해 별도 폐기 프로세스에서 각각 --exact --include-ignored --test-threads=1로 실행했다. 통과 11, 실패·미등록·시간 초과 0이다. 나머지 825개는 미실행이다.

| 표적 | 결과 |
| --- | --- |
| native_protected_selected_page_hwp | 통과 |
| native_protected_selected_page_hwpx | 통과 |
| native_protected_first_page_hwpx | 통과 |
| native_local_two_dirty_and_one_saved_reference_require_all_originals | 통과 |
| native_local_reference_pair_with_two_dirty_tabs_sends_only_the_selected_snapshot | 통과 |
| native_openai_reference_uses_only_the_approved_open_tab_excerpt | 통과 |
| n032_regular_menu_reads_and_replans_without_document_edits | 통과 |
| n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats | 통과 |
| n014_middle_text_box_selection_reopens_only_for_its_owner | 통과 |
| docx_import_shell_selection_approval_and_file_races | 통과 |
| g039_native_style_alignment_hwp | 통과 |

보호 문서 양형식의 선택 쪽 시험은 그리기에서 선택한 실제 GDI 논리 글꼴 굵기와 교체 파일의 그리기 거절을 확인했다. 글리프 픽셀 두께는 미측정이다. DOCX는 격리 창의 경로 선택 포트, 소유 검토 창, 승인·파일 경합을 합성 파일에서 확인했다. G039 HWP 시험의 합성 입력은 전후 지문이 같다. 기존 15차 스냅샷을 별도 이름으로 보존하고 검수 후보만 기존 절대 빌드 경로에 배치했다. 실행 뒤 15차 스냅샷과 EXE를 복원하고 18차 EXE·아카이브를 별도 보관했다. 15·17차 아카이브·실행 로그·EXE·준비 엔진·선정 시료 등 11개 보존 항목의 전후 SHA가 모두 일치했다.

| 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 77868e4da4dd5e1ce0296618210bc5f762ac1d647d9ee7aec05b2af7c9eda3a1 |
| type-regular.log | dd7e3f8a5ee3ee43ae1f9a2fa3857a9079fff765ec6e41523bcbcd9114a4424c |
| type-isolated.log | 676d59f3eb2c25144d9a70ab887151c9b9dd1c2a87ac52fb7749398ec6ac53ed |
| cargo-test.jsonl | 6549c094158ad86068cc885c0d4eacf309d2568c2dab7c3c16cb72ec8f12f6dd |
| test-list.log | c1d2716d9db49f68cb83b454f871ce1dfe34500752fafd2ff7efa20b8006799c |
| hwnd-driver.log | f2c32d75141be50f09581cc1140caef9afee9db02702d541d7426b537667a65b |
| preserved-before.json 및 preserved-after.json | 14d57e5ff5aab8c41325fc4ae072cd7071bd35b5481b655820378611981c467b |
| fixture-before.json 및 fixture-after.json | d66f49d5c4f150fd4b41b808bcc9cd418daa38db67bbaad9315dd51a530f4222 |
| menu-check.log | 49aa8f3d3290c42ec09fb4eb2b5ca44c87864f7bd1da9389987047c99341326f |

정규 설치, 한글 2024, 물리 입력·인쇄, 운영 프로필·계정·모델 및 외부 요청은 미실행이다.

## HWPX 스타일 추가 회귀

2026-11-27 KST에 같은 격리 EXE의 SHA-256을 대조하고 `window::window_body_style::g039_win32::g039_native_style_alignment_hwpx`를 별도 폐기 프로필에서 실행했다. 기본 셸은 격리 데스크톱을 만들 때 `0x80070005`로 중단됐다. 격리 데스크톱 권한을 승인한 셸에서 같은 시험이 1건 통과했고, 합성 HWPX 입력의 전후 SHA-256이 일치했다. 18차의 실제 Windows 시험은 기본 11건과 이 추가 시험을 합쳐 12건이다.

추가 로그 `build/nr26/batch18-g039-hwpx-29d3281165c54bfda9b01a732f35b139/exact.log`의 SHA-256은 `b822a75c33fb15b285f2dc1862e819f5da96962e77750fd5995886ae19457993`이다.
