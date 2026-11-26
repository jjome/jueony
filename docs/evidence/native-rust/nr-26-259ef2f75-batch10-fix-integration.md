# NR-26 열 번째 Windows 통합 검수 수정 후보

기준 원본 0d7b2e2693f724985dfdbe68f7bf53b218aba961에 5f699c38749afdcc080d4c264ad723dd2538a50a 한 건만 적용했다. 차이는 window_protected_open_test.rs에서 response_control을 pop_front() 전에 복사하는 테스트 borrow 수정뿐이다. 후보 259ef2f7541fe234c62f11ef258a82c0c80e91af, 트리 77737ca801ec56b9e82bef65e4d8ebf21a1e4e69, 전체 추적 소스 아카이브 SHA-256 74415318d43b1ef4a77da08cc1ca0bb148513c66446dd9fe01cdd9f2fe3f8fe4.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | e97545f05d50880a8de56816375fd53890b68485cdf142a59aed925e564af467 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | ca46df307c6c0588ebfcbd6bf350c84250cbc983c36f71e5064a9d4cc3925e9d |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | 69cbfe8519085b6bec056249009e7a8d3c6d899d07fb2553a89c67f145b2b606 |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 c602280a3c98c19c9179a8899a42906f18e3aa566fbd4d75322eb95f65ee3bde.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_protected_open_menu_hwp | FAIL (1) | f414de72871a44e65c95a9c2162a06482e0e3db1eb5aae4148c5da5b47d02a75 | fae3d1eaaa031f5dbdb4bc32d8d45e6a5db4b552f3e5829eb14cd9f4710d671e |
| native_protected_open_menu_hwpx | FAIL (1) | 5b58f7c796135252497badc2a9a11589f84c90b56b05ded50576d79a63fc7ca1 | fae3d1eaaa031f5dbdb4bc32d8d45e6a5db4b552f3e5829eb14cd9f4710d671e |
| tab_close_confirmation_rejects_a_different_document_or_revision | PASS | 87dead1951f4e47be5acf01d3eb49415d486e407f85e9af704f9864620c670db | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| rejected_tab_projection_leaves_the_session_and_documents_unchanged | PASS | 6f4a582310ac97889126ae8b42e9de08ad3343adb7eeda74c80b5b597897e6c4 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_document_tabs_isolate_document_state | PASS | e99f069e2fa76f46c055bbd508c8e1f5d255fe8f2f9006a5a136823eecf9a045 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| g114_whole_table_clipboard_roundtrip_with_one_undo | PASS | 9b8c227f2370ebd94232882809cc4d78208caa80f6f56907b207ddd0b027c1d1 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| endnote_view_rejects_another_supported_owner_with_the_same_fingerprint | NOT_RUN (NOT_LISTED) | — | — |
| native_openai_n009_stored_sum_refresh_uses_a_local_plan | PASS | 3d5ce8e0fa02bbe983b994955663e5c25a317f3f732081a21de6232640116cf6 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_reference_set_with_one_clean_parked_tab_uses_saved_source | PASS | a5176f19b55166646a0535181c831e1d3897a834939e864e5cd5b12916dac38a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_open_reference_set_keeps_three_tied_sources_in_selection_order | PASS | 8086c620f3f773a6b0d960ae39c32bafee80185f8ee72e72f7daee11d69a1697 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_reference_uses_only_the_approved_open_tab_excerpt | PASS | ad68f23716ff5ff481e60906cea71fab6f7a07eae731c0516ab06da2929f9a6e | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 8 통과, 2 실패, 1 미실행. 시험 EXE SHA-256 e53858dd8d3aac0147b5ca71ca825bcff6b59328be0c173bcb9a253cc8b64336, 래퍼 rlib SHA-256 2f81eb31dcc354f3ec2dfa71971007af04141186b46a94d40fd0dac29266bb54. 메모리·경쟁 프로세스 게이트 로그 SHA-256 ee713304497301285a075bcf29b23b7792b33053e67d53ebe80a2567b7c90063. 원시 소스·명령·로그는 전용 작업트리 build/nr26/259ef2f75에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

원본 타입 실패와 미실행 기록은 bcb5443de38d74e0fa6da9d618a84690a0cf09f4에 보존했다. 수정 후보에서는 일반·격리 타입이 종료 0이었고 E0502는 재현되지 않았다. 메뉴와 디스패치 소스는 원본과 동일함을 Git으로 대조했다. 사용자 프로필·원격·설치는 사용하지 않았다.

ff812573 완료 영수증과 비경합을 확인했다. 링크 시작 시 물리 3.80GiB, 커밋 여유 29.89GiB, 경쟁 프로세스 0개였다. opt-level=0, debuginfo=0, 단일 링커 스레드로 격리 앱을 한 번 링크했다. --list의 전체 이름으로 고유 폐기 프로필에서 별도 실행했다. 탭 닫기·투영·탭 격리, G114, N009 SUM, 로컬·공식 OpenAI 참조 세 건이 통과했다. 동일 지문 다른 미주 소유자 시험은 footnote_view.rs의 표적이고 이 앱 --list에 없어 미실행이다.

보호 Open 두 형식은 전용 격리 자식 모드에서 정확히 한 건을 선택해 각각 종료 1이었다. Shell 반환, 암호 입력 취소·오입력 다음에 오류 모달의 소유·클래스·제목과 정적 안내 문구 대조는 모두 일치했다. 버튼은 하나였지만 기대 확인 버튼과 직접 응답 ID 대조가 불일치했고, 암호 입력 컨트롤은 없었다. 이 결과는 표시된 오류 메시지까지 입증한다. 하니스가 오류창을 닫지 못해 올바른 암호 및 후속 보존 단계는 미입증이다. 제품이 오류 메시지를 표시하지 않는 회귀는 관측되지 않았다. 원시 단계 로그는 상태·개수·대조 여부만 보관한다.
