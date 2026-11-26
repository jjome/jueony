# NR-26 일곱 번째 Windows 통합 검수

기준 027363e845ceb965328bae931298ebaabd658e34. 8ee2fdddd, c0e3e26e4, 40a0a1d17, aecf67e66, 7dc516df6, 4cb1a2fb7, 77c5d81ca, 07a71c9d3, a80c347fa, 5ef199257, 2257f2efc, 5828588c0을 지정 순서로 충돌 없이 적용했다. 후보 ec9e45f7c01e18488e953059fcdd9049d25111e8, 트리 996730fa7b0854af052a89752a6459ea37f3b46b, 전체 추적 소스 아카이브 SHA-256 3300c98b92f6a8f5464c4db6e6250cee50951c6af151c0ca4003456d371ed4b7.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | c996c3a609b624f8f8bf03b121cb5cd3ff30bcb11d54c11e568d72bd33223a6f |
| 격리 Win32·루프백 타입 검사 | 종료 0 | d978f72f8485b57b6b92e09aff574e6e6067c0c1f6b87fb58f4a3a382e4e85f9 |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 d474c0da2c463096b22d951ad5cc237561930624535f7d01b8d41b7098468eb5.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_n038_records_and_replays_spaced_bottom_caption | PASS | f8abff71b6d20a3938c50282f18a6d18ef853f64209f28bdebdfe4571844dc60 | c85faf41b8e4704fff86b8dfa4bc96e00418eaf281005851575cca8162dfe250 |
| native_n038_records_and_replays_split_top_caption | PASS | df62ee7d2a8fba7d19e73bfda881a9c0f3a6c35bedb08a28282d66408a4fb914 | c85faf41b8e4704fff86b8dfa4bc96e00418eaf281005851575cca8162dfe250 |
| representative_fonts_win32_preserve_selection_and_round_trip_both_formats | PASS | c2d7ddd8c3a9d444efc673b1a5ec9ede58454bca1137a36223bedebecdbee04f | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| import_body_style_menu_preserves_source_and_target_history | PASS | 27246f3a1365bd1743ac9b2cbcc4a7c8b51933ae1604da65ecbd306f2222b7d0 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| b090_symbol_replaces_mixed_reverse_selection_and_undoes_once | PASS | b5a3d70ced99596c0cc37f9455c542e3c7aee3d375389a755e438806b0bb945a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n005_hwp_3x1 | FAIL (TIMEOUT) | 5751f86bb1b74634f73c275bcdbfbf838d78e84e9a930cd7f2ec0c798607a93a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_open_reference_pair_keeps_selected_source_through_approval | PASS | dc8661640f181c35f8a08f7586ee99711bf9ef3fc7d0677572d22e4f24fa81ed | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_reference_uses_only_the_approved_open_tab_excerpt | PASS | 799310c97d01b9438c0d57c8d542b9ff75782b29e76c19bef15996ad5b35bb80 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_business_form_menu_saves_only_approved_new_paths | PASS | 374425a268d8e9079366b08a3b0e094ec11a11ca3d9498179ed8462cd5edd896 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_selected_png_resize_modal_recovers_both_formats | PASS | bb20ec6c46b966366b8b9706216319af4f04f93586f62971047bebbc709802ce | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| page_boundaries_and_empty_pages_survive_reopening_without_clobbering | NOT_RUN (NOT_LISTED) | — | — |
| body_clipboard_pastes_in_one_undo_step_and_rejects_unsupported_text_in_both_formats | PASS | 010429dc1f9cf9d9ceb5f41f30096466977153278f06e31226f9a5ec7a956eb0 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 10 통과, 1 실패, 1 미실행. 시험 EXE SHA-256 fcf055ed60c4ee29eaaff70990830ab10e86d2c28c6533e60067ca0900ee55ff, 래퍼 rlib SHA-256 7d398ba2a102e190b2989ebf37001a55bbe4fd6241cced8cff0c372c2c29ab8b. 메모리·경쟁 프로세스 게이트 로그 SHA-256 29459d73132c703cbef2a205d50c4337f693bd3ab16bba1f406bb2ec28cefc9a. 원시 소스·명령·로그는 전용 작업트리 build/nr26/ec9e45f7c에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

가용 물리 메모리 3.85GiB, Windows 커밋 여유 30.40GiB, 경쟁 컴파일러 0개에서 opt-level=0, debuginfo=0, 링커 단일 스레드로 한 번 링크했다. 각 표적은 시험 앱 --list에서 모듈 포함 이름을 확인하고 고유 폐기 프로필에서 개별 --exact로 실행했다. 등록된 통과 표적은 각각 최상위 한 건 통과를 확인했다. 본문 클립보드 표적은 앱에 등록돼 통과했고, 페이지 경계·빈 쪽 표적은 앱에 없어서 미실행이다. #01의 등록 경합 표적은 이 실행에 포함하지 않았다.

N005 HWP 3×1은 여러 쪽, 보호·병합 셀, 낮은 행, 잘림 및 가운데 정렬 입력의 거절과 원본·Undo 보존을 출력한 뒤 90초 제한에 도달했다. 소스에는 수동 사례가 지원하지 않는다는 전제에서 ModelSubdivideVerticalThirds를 모달 드라이버 없이 호출하는 옛 가드가 남아 있다. 새 3×1 지원으로 이 호출이 모달에 도달했을 가능성이 높지만, 타임아웃 때 창 자체를 계측하지 않았다. 최초 실행기가 직접 시작한 프로세스를 정리한 뒤 이 배치 전용 EXE 경로에 해당하는 잔존 프로세스 PID 8436만 정리했다. 잔존 PID의 부모 정보는 별도로 채집하지 않았다. 나머지는 같은 EXE를 사용해 개별 실행했고, 추가 링크나 제품 소스 수정은 없었다.
