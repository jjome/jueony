# NR-26 15차 Windows 통합 검수 준비

기준은 로컬 main `6c5bb4cdea3fc75b03aeebc574909e01a8ee0464`다. `5358cd770 5df9622b9 255f7b0f3 2595248b6 a7bd56fdb 86765b498 1f5a48898`을 이 순서대로 적용했다. 독립 소스는 `312e82386ed15f15a110cfc22d5f41c5912fde3f`, 트리는 `2eb53777835f0dc97b9736bcec3640841358c4fd`다. N005의 마지막 적용에서 근거 문서만 충돌하여 256패치 첫 실패와 최종 래퍼 실행 기록을 모두 보존했다. 제품과 시험 코드 충돌은 없었다. 이 배치는 해당 256패치 실행 결과를 집계하지 않는다.

전용 검수 폴더는 `build/nr26/batch15`다. 제품은 `product.tar`에서 `product`에 전개했다. 표준 `scripts/Build-DocumentEngine.ps1 -PrepareOnly`를 별도 로컬 스크래치에서 원본 그대로 실행했다. 고정 upstream `1a76570e833917d15817415a53c09ad61ab3203f`를 읽어 추적 빌드 입력만 내보냈다. 준비는 종료 코드 0이며 각 패치의 적용 후 역적용 검사를 포함한다. 새 엔진 ID `ccf528d99a449241`의 첫 256개 이름과 SHA가 기존 준비본과 순서대로 일치한다. 기존 256 준비본과 원본 upstream은 그대로 보존했다. 메뉴 ID는 자동 배정 discriminant까지 계산하여 294개 중복 0이며, 1852의 등록과 디스패치는 ParagraphStyleAlignment다. `git diff --check 6c5bb4cde 312e82386`은 통과했다.

| 입력 또는 로그 | SHA-256 |
| --- | --- |
| product.tar | `ee6834b38983a0140d19505029e83be8b92722ea1f138be824c0d627dbd724ca` |
| source/build/rhwp-engine/source-ccf528d99a449241/.jueony-prepared.json | `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390` |
| 기존 256 준비 매니페스트 | `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611` |
| 추가 G039 패치 | `595e29b01b964dd611641bd0e1442d3bd4293d97593e18a322a8c6b3d4c68224` |
| apps/editor-native/Cargo.lock | `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7` |
| engine/rhwp-wrap/Cargo.lock | `ad9df71f2ad6ff64486d71955e645e61c6ecb25b18508e1ded2a2eb3f1c8cc6a` |
| prepare-257.log | `f32e2ad75b5c8c196f8d7f8f8f32cf3528ff34e078254f667b61529535667762` |
| menu-check.log | `083b2bb2e19c5edd8e9a57509873fefa817d3e3603d349c4874650fbac55d463` |

#05의 `build/g039-257/fixtures-2595248b6`에서 읽기 전용 사본 두 개를 확보했다. `fixtures/source.hwp`는 `921a959e5bd9816eed80c67f18c8316c32f3001bd5f0eeea303511dfab13573c`이고 `fixtures/source.hwpx`는 `047f0039f89e5cd048cb9896517b527ab828d4186dcf2f068275f25edc8d2ca0`다. 실행 하니스는 이 사본 폴더를 `JUEONY_G039_SYNTHETIC_FIXTURES`에 지정하고 실행 전후 SHA를 비교한다.

#05의 같은 작업 디렉터리에 있는 `target/x86_64-pc-windows-gnu/debug/deps/librhwp.rlib`의 SHA는 `103d25b3a88e5ac49630da3b178c0b4e043af395474657c6ea36da8f3ddd0c5d`다. #05의 준비 매니페스트 바이트 SHA는 `45f938c5ad50231372df78306a4aaa6b950f06c0e93fe9aebe2f7303ad4f92ff`이며, 별도로 생성한 공식 매니페스트와 고정 upstream·source ID·순서 있는 패치 257항이 같다. 양쪽의 `src/document_core/commands/style_references.rs` 대조 SHA는 `bbf19ef9601aa1ab8c12c723a49f5a5a09784a5f89a378b44eedf51607b290f6`다. 독립 앱 링크는 이 엔진 및 기존 외부 의존 캐시가 Rust의 종속성 검증을 통과하는 경우만 재사용하며, 래퍼와 앱은 이 배치의 제품에서 생성한다.

타입 검사는 Windows GNU `cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native`와 동일 명령에 `--tests --features native-isolated-desktop-tests,model-loopback-tests`를 더한 구성이다. 이 문서는 소스·엔진·시료 준비 근거다. 타입·링크와 실제 HWND 결과는 후속 근거에서 집계한다.

## 타입 검사 및 엔진 캐시 재사용 조건

고정 312e82386 아카이브에서 두 Windows GNU 타입 검사 모두 종료 코드 0이다. 격리 구성은 앱 테스트 타깃까지 타입을 확인했다. type-regular.log SHA-256은 92859ad7342f2cc226f89436cace128e4fd50e2b241bb53a593e64f2a9adb448이고 type-isolated.log SHA-256은 541ed9123f4578f8663458f66e3a4335d659d4a3999dc29931d8489bd82f3f9d다.

최초 직접 링크 시도는 앱 링크 전 래퍼에서 E0463과 연쇄 오류로 중단됐다. probe-rhwp.log에서 엔진 rlib만 가져가는 작은 메타데이터 빌드가 선행 원인인 호스트 proc-macro wasm_bindgen_macro 누락을 재현했다. #05의 target/debug/deps를 Windows 타깃 target/x86_64-pc-windows-gnu/debug/deps와 함께 Rust 탐색 경로에 넣자 동일 엔진 rlib의 메타데이터 프로브가 종료 코드 0이었다. 제품과 시험 코드를 수정하지 않았다. 최초 실패 로그 SHA-256은 9cf74c22cea5d76dbf138130b029e27f4e6c4dfb324aeab1892865d1b6e3a422다.

호스트 경로를 보완한 직접 재사용에서 래퍼는 E0277을 반환했다. 두 캐시 모두 serde_core 1.0.229였지만 출처별 Cargo 빌드의 crate identity가 달라 엔진의 ParaShape 등은 다른 serde_core의 Serialize로 간주됐다. 이 실행은 앱 링크 전 중단했다. direct-link-reuse/wrapper.log SHA-256은 28a5e0334fe9282b1c0423ccea9a9a9bc4a8358e15c4a79db277c8176866b5dc다.

대체 실행은 같은 product 격리 소스의 cargo test --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native --no-run --features native-isolated-desktop-tests,model-loopback-tests다. cargo-test-command.json에 있는 설정으로 엔진·래퍼·앱 최적화 0, 디버그 심볼과 LTO 비활성, 링커 스레드 1을 적용했다. 저우선순위 실행을 시작할 때 가용 물리 메모리는 2,311,036,928바이트, 커밋 여유는 32,202,289,152바이트였고 경합 컴파일러가 없었다. 정규 출시 빌드 성능이나 패키지 결과를 이 구성으로 판단하지 않는다.

## 같은 후보의 실제 격리 Win32 실행

일관된 257패치 Cargo 의존 그래프의 빌드와 테스트 목록 생성은 종료 코드 0이다. 테스트는 829개가 등록됐고 이번에는 이름을 확정한 10개만 별도 폐기 프로세스에서 --exact --include-ignored --test-threads=1로 실행했다. 각 최상위 실행은 표적 1개이며 일부는 자체 격리 자식의 동일 표적 결과도 함께 출력한다. 통과 8, 실패 2, 미등록 0, 시간 초과 0이다. 상위 실행기의 종료 코드는 1이다.

| 표적 | 결과 |
| --- | --- |
| g039_native_style_alignment_hwp | 실패 101 |
| g039_native_style_alignment_hwpx | 실패 101 |
| native_rectangle_size_macro_records_and_replays_both_formats | 통과 0 |
| native_basic_rectangle_paints_owner_bounds_in_both_formats | 통과 0 |
| native_openai_n007_append_title_xml | 통과 0 |
| native_protected_selected_page_hwpx | 통과 0 |
| n015_rectangle_triple_reopens_exact_order_in_both_formats | 통과 0 |
| native_agent_candidate_activity_save_dialog | 통과 0 |
| native_openai_n005_hwp_2x2 | 통과 0 |
| native_openai_n005_hwp_3x1 | 통과 0 |

G039 두 형식은 실제 1852 진입, 두 소유 팝업 및 소유 승인창을 확인했다. 두 번 모두 window_g039_style_alignment_test.rs:109의 result.comparison && result.changed_target 단언이 실패했다. 하니스는 승인창의 전후 문구와 목표 값을 묶어 검사한다. 실패 로그에 실제 전후 문자열이나 어느 호출의 boolean이 실패했는지가 없어 메뉴 선택, 비교값, 대상 변경 중 어느 조건이 어긋났는지는 확정하지 않았다. 양형식 G039의 승인·거절·저장·Undo 전체 성공은 미입증이다. 폐기 환경의 G039 시료 두 개는 사본 사용 전후 SHA가 일치했다.

| 산출물 | SHA-256 |
| --- | --- |
| 격리 EXE build/nr26/7641811bb/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-7e38f4d69795e038.exe | da254215542f44457a6dffdb04283ff51cdba0dbacbf328ab64da5cbbced2c25 |
| cargo-test.jsonl | 98f479e867ca00d98cd77223485c51ba1d9050db63701ec7b286a74b7df05486 |
| cargo-test.stderr.log | 1bd4256118c99cffbb4f138fb7f27b799e0523e131e2479c9c5d45f09fe66f80 |
| test-list.log | 41a4843fad53e8122400fe5df81ca82490fd974206d669387fcb98ad9ed5d592 |
| hwnd-driver.log | ca401ffb45151b7b30521dcb61437ee2c9775801823ad804faef5f6c6dd3db63 |
| approved-hwnd/g039_native_style_alignment_hwp.stderr.log | 888718636b520c5d66f0c1d3ac7d0d889306488bd1b16669d8f3e868735cc79b |
| approved-hwnd/g039_native_style_alignment_hwpx.stderr.log | 3d2a2198e38faff3c23f698ca038299c1805965b3d811bae168397eb4f2be677 |
| fixture-after.json | 5498761cfcc3340cf7c99b39db922250e247fd38010a0151d84f32b6dcbc44fe |

정규 배포 설치, 한글 2024, 실제 물리 입력과 출력 장치, 운영 계정 및 외부 모델은 미실행이다.
