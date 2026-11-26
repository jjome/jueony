# NR-26 16차 256패치 Windows 통합 검수

기준 로컬 main `155fd7e761d9115d1a49eaa2db09fc48afa1eb59`에 `ce54d66f8 efe22b0f7 9991f00e5 1c975c022 da421da29 d802a461d`를 순서대로 적용했다. 충돌 없이 생성한 제품 후보는 `d2197995e7e21c08bdb064f797db14631a4104eb`, 트리는 `a529e2f79b5d53c9fec0018a10d261b8282d0216`다. G039 257패치 변경은 이후 검수 대상으로 남겼다.

전용 검수 경로는 `build/nr26/batch16`다. 정확한 후보 아카이브 `product.tar` SHA-256은 `ceb7f80c4486789c2440e8ecee8a60552f58307c63beb316dee4b51b4b7055f4`다. 아카이브를 `product`에 풀고 기존 rhwp 준비본 `2d33cc40da36477e` 256패치를 연결했다. 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이고 앱 Cargo.lock SHA-256은 `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7`다. 15차 제품 아카이브, Cargo 테스트 명령 프로필, EXE와 기존 준비본의 지문을 `preserved-before.json`에 기록했다. 이 배치의 타입 출력과 격리 앱 출력은 각각 새 경로에 둔다.

`git diff --check 155fd7e76 d2197995e` 통과. 자동 할당값을 포함한 MenuCommand ID 293개를 확인했고 중복은 0개다. 원시 결과는 `menu-check.log`다. 타입 검사 명령은 잠긴 오프라인 Windows GNU release `cargo check --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native`이며 격리 구성에는 `--tests --features native-isolated-desktop-tests,model-loopback-tests`를 더한다. 타입 및 실제 실행 결과는 별도 기록한다.

## 타입 및 실제 격리 실행

기본과 격리/루프백 타입 검사 모두 종료 코드 0. 기존 호환 256 Windows GNU 의존 캐시를 읽기 전용으로 사용하여 정확한 후보의 래퍼·앱 라이브러리와 격리 EXE를 생성했다. 저우선순위·opt-level 0·debuginfo 0·링커 1스레드, 시작 가용 물리 4,573,638,656바이트·커밋 32,472,150,016바이트, 경합 컴파일러 0개. 래퍼·앱 라이브러리·앱 테스트 빌드와 목록 생성 모두 종료 코드 0.

등록 832개 중 요청된 이름 11개를 모듈 경로까지 확정해 별도 폐기 프로세스에서 --exact --include-ignored --test-threads=1로 각각 1개 실행했다. 통과 11, 실패 0, 미등록 0, 시간 초과 0. 나머지 등록 시험 821개는 미실행이다.

| 확인 범위 | 정확 필터 |
| --- | --- |
| N032 읽기 포트·탭 가드 | read_suggestion_uses_the_typed_port_and_retains_the_tab_guard |
| N032 일반 메뉴와 재계획, 문서 편집 없음 | n032_regular_menu_reads_and_replans_without_document_edits |
| R07 원래 소유자 요구 | native_parked_dirty_reference_snapshot_requires_its_original_owner |
| R07 두 수정 탭 중 선택 스냅샷 | native_local_reference_pair_with_two_dirty_tabs_sends_only_the_selected_snapshot |
| R07 깨끗한 비활성 탭의 저장 출처 | native_local_reference_set_with_one_clean_parked_tab_uses_saved_source |
| 승인된 열린 탭 발췌만 사용 | native_openai_reference_uses_only_the_approved_open_tab_excerpt |
| 셀의 Unicode 문단 범위 | table_cell_selection_edits_only_its_scoped_unicode_paragraph |
| N021 직접 셀 양형식 Ctrl+Shift 경계 | n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats |
| N014 중간 글상자 선택의 소유 문서 재열기 | n014_middle_text_box_selection_reopens_only_for_its_owner |
| N005 HWP 2×2 | native_openai_n005_hwp_2x2 |
| 사각형 두 축 매크로 양형식 | native_rectangle_size_macro_records_and_replays_both_formats |

| 산출물 | SHA-256 |
| --- | --- |
| direct-link/isolated-app-tests.exe | 411215506f268ac528f9e5980d2a75476baa720b3ead12598b895c465d911ea5 |
| type-regular.log | dd55215a84c210354304a17b7e008ddf0e182e51974df72b97a12411f44f9b74 |
| type-isolated.log | 980fb4f06e0ad3190c8a65206677698bbdfabd975bdfa31cde0d6b8c9adee7f1 |
| menu-check.log | c5b16e7b6fca5f9e1882aa688bbc2169f2325ad4a1ed8bb2741835a40a2c6165 |
| test-list.log | 5e00575280a95a166ceb7a947414dea63507ddc329fd6f5476a7a8ef90d57252 |
| hwnd-driver.log | 98c2323ab69e47ebec93688d0b15aaed9cefe30e99c8a3e8008261ccb0586456 |
| direct-link/dependency-hashes.json | f75f49992d28704ae00137d1490dbcf06b82259e7ca3463622323daddeeb4bb8 |
| preserved-before.json 및 preserved-after.json | cf58b95fad45924b3270b65c7cafc6bd9cb4b1b8ecce4cb3dece04e2421e7dcc |

15차 아카이브·프로필 명령·격리 EXE 및 256 준비 매니페스트는 전후 지문이 같았다. 운영 설치, 개인 프로필, 운영 계정, 외부 요청, 한글 2024, 물리 입력 및 출력 장치는 미실행이다.
