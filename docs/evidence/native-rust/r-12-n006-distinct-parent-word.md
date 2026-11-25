# N006 동일 단어의 중첩 부모 범위

기준 `057f5fc655fda69e46c8c6d5810e71896f7b26e9`. 기존 정규 N006 읽기 1700과 중첩 단어 교체는 별도 경로다. 후자는 승인 시 정확한 `NestedCellAddress`, 현재 문서 리비전, 업무/채팅과 원문을 재검사하고 기존 단일 Find/Replace 포트를 통해 한 편집을 수행한다. 이미 있는 기능을 재사용해 제품과 메뉴 등록은 바꾸지 않았다. 별도 편집 전 저장 사본 preflight는 현재 포트에 없으며 이번 회귀에서 추가하지 않았다.

두 바깥 부모 셀의 동일한 안쪽 행·열·문단에 같은 단어가 보이는 합성 문서를 작성한다. 회귀는 두 번째 부모에 대한 취소와 승인 후 첫째 부모로 이동한 경우의 거절, 두 번째 부모만의 정상 교체, 보호 셀 비노출과 표시 보존, HWP/HWPX의 사본 재열기와 원본 바이트 및 단일 Undo를 단언한다.

공식 준비 캐시 `2d33cc40da36477e`에서 일반 Windows GNU `cargo check --release --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests,model-loopback-tests --tests` 통과. 로그 `build/rhwp-wrap/a042-ai/n006-distinct-parent-check.log`. 01 릴리스 suite와 다른 대형 링크를 병행하지 않는 조건으로 런타임 재검증은 대기한다. 링크 허용 후 같은 옵션에서 `cargo test --bin jueony-editor-native -- n006_equal_words_in_distinct_parents_keep_approval_bound_in_both_formats --test-threads=1 --nocapture`로 실행한다. 실계정·실자료는 사용하지 않았다.
