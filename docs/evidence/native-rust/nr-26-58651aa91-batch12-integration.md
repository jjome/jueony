# NR-26 열두 번째 Windows 통합 검수

기준 5fb0661988c92b7aeebfad60447dd5c20bed0c36에 6983dd63b, 1dd81a03d, 63ef0f7e2, f8e803bd1, 564ef8797을 순서대로 적용했다. 후보 58651aa91ae88b7adf584f592e01f8447fbd01eb, 트리 9b63f8c6c2246169f48308f34c05f1a0e9ab9249, 전체 추적 소스 아카이브 SHA-256 bb186715c936b2fdcab3e805038c344b9609f6cad2e8e7f93dfa81f3e1b7dacb.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 8b226c20ebc5d05952f86cf461ec46a5d06bb14aff606142393b224a09eb1cef |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 5e4b25fb06fe6ec8d6fd783d01b5c9857447b9071680e82217186cb2c9a700f8 |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 b08fdac943b644ad7d7e7a2d148cecdaebc0bbdf9c574e5ac5bc5ddff9b6f8ba.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_protected_first_page_hwp | PASS | 34c30c97c511e89d6eac6eac4ddb045611546c3959ac01db799d17a9c0bf19a1 | 890ff0042b0328a78991f73d67a4becb0522a38b6e55fa0845b352f73cb46c5d |
| native_protected_first_page_hwpx | PASS | ea6847b695ddaa13ebbc69b80a378724f0bf3ac69481d5c390199e7d69787493 | 890ff0042b0328a78991f73d67a4becb0522a38b6e55fa0845b352f73cb46c5d |
| native_protected_open_menu_hwp | PASS | b64dafd7e2541233af0f22dc53c9d3eb495814588dd613c0ca43639d083c50b4 | 859ccef784f10ec7acf277f9a87c5335040974442a033f848d448c1680377c10 |
| native_protected_open_menu_hwpx | PASS | a1eff436dd33ca214668b21940352f60b7c96eda5e9d90908707789bf497006a | 859ccef784f10ec7acf277f9a87c5335040974442a033f848d448c1680377c10 |
| native_password_copy_menu_hwp | PASS | b213260fde5e91c2d15b4ba8dcac0e96d7db7d4d00188eabb3344bd91ad7ee37 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_basic_rectangle_paints_owner_bounds_in_both_formats | PASS | baf186e926eb61b3eec8950c7b4b44b24f42c3fdf6d9302e9307e58bbf78b4b1 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| partial_window_startup_releases_owned_menu_without_posting_quit | PASS | d93e2a35efefa1f7a7d65099b751c068e9a0023d986ad68cfdd5c6131a2be6c7 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| folder_manager_rejects_a_workspace_deactivated_by_another_store | PASS | 776549debf2e3fe60566f4b68497b15555c2e869651c5e3f1054885aa0bcd2f5 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_document_tabs_isolate_document_state | PASS | 4fcc31f62757d032b2c6ee56b87cd9418b14200aa7e7d84fe4f925ad6467cc36 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| docx_import_shell_selection_approval_and_file_races | PASS | 224db6eb1fe3bcd235a8d182f7ca0d937a8a6a145fa777c28650f63f96abd2d9 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 10 통과, 0 실패, 0 미실행. 시험 EXE SHA-256 9632db55a1c3e779018356f1ccd82720b2bbc0afae5b087b8176e1e9a9ebc807, 래퍼 rlib SHA-256 f6e28aa9e3a2fe88077d0e09785e1e958272a82d776fe9872a5c3e26e7acc281. 메모리·경쟁 프로세스 게이트 로그 SHA-256 d20f49e2418f3b03700e5d5b15daa4835cd447c8d9cb48b5e258434818d04a19. 원시 소스·명령·로그는 전용 작업트리 build/nr26/58651aa91에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

기존 256패치 엔진을 유지했다. 타입 시작과 앱 링크 시작 모두 경쟁 프로세스가 없었고, 앱 링크는 물리 3.80GiB 및 커밋 여유 30.34GiB에서 opt-level=0, debuginfo=0, 단일 스레드로 한 번 실행했다. --list에서 확인한 모듈 포함 이름마다 고유 폐기 프로필의 별도 --exact를 실행했고 최상위 시험당 한 건 통과를 확인했다.

보호 첫 쪽 HWP·HWPX는 소유 미리보기의 paint receipt, 동일 바이트 파일 교체 거절 및 활성 탭·원본·미저장 편집·복구 상태 보존을 확인했다. 보호 Open 두 형식과 HWP 암호 사본도 통과했다. 초기 창 실패 시험은 같은 스레드에서 실패한 HWND·메뉴 해제와 WM_QUIT 부재를 확인한 뒤 정상 Window를 다시 생성하고 정리했다. 사각형 소유 경계 렌더, 비활성화된 업무의 폴더 관리자 거절, 탭 격리도 통과했다. DOCX 실제 소유 Shell 선택·승인·파일 경합 표적은 같은 EXE의 --list에 있어 추가 링크 없이 한 건 실행했다. G039 오버레이는 이 배치 밖이다.
