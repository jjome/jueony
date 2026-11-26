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
