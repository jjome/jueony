# NR-11 G113 HWP 라틴 run 독립 래퍼 시험 설계

선행 후보는 `390d9c9a2ffc21fa233ec968ce11a89afe796d76`이다. 46차의 실제 HWP writer 및 순서 음성 표적 두 건이 통과하면, 시험 모듈에서만 `g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`를 추가한다.

## 진입 전 검사

- 합성 HWP를 저장 후 다시 열어 일반 본문 `한AB끝`을 사용한다. UTF-8 바이트 `3..5`와 엔진 문자 인덱스 `1..3`이 정확히 일치하고 `AB` 전체가 같은 유효 CharShape를 사용하는지 확인한다. 좌우 한글의 유효 스타일과 참조도 기록한다.
- 기존 writer에서 보존 가능한 HWP DocInfo 및 구역인지 확인한다. 라틴 슬롯 1의 기존 ID와 한도, 새 이름 부재, 확인된 합성 TTF 종류를 검사한다. 여섯 다른 ID는 원본 CharShape에서 얻는다. 허용 차이를 독립적으로 계산할 수 없는 파일은 편집 경계에 진입하지 않는다.
- 현재 공개 `add_verified_ttf_to_body_fonts`는 HWP에서 거절을 유지한다. 기존 내부 추가 분기의 내보내기는 HWPX용이므로 그대로 호출하면 HWP 검사가 되지 않는다. 시험 안에서만 래퍼의 `atomic_edit`와 엔진의 `apply_char_format_native`를 사용하고, 복제한 DocInfo로 기대 선언과 CharShape를 미리 계산한다. 이름만 맞거나 원시 보존을 확인할 수 없는 경우에는 이 시험에서조차 성공으로 간주하지 않는다.

## 합성 적용, 저장·재열기, 한 번 복원

1. 변경 전 열린 문서의 동일 형식 직렬화, DocInfo 원시 스트림, 선언/글자 모양 지문, 구역 및 원본 폐기 파일 바이트를 확보한다. 체크포인트 하나를 만든다.
2. 시험 편집 한 번으로 라틴 슬롯 끝에 얼굴을 추가하고 두 문자의 CharShape만 바꾼다. 다른 여섯 참조와 CharShape 속성은 고정한다. 두 이웃의 유효 CharShape ID와 원시 레코드 지문, 텍스트 전체와 다른 구역 지문을 대조한다.
3. 별도 폐기 HWP에 내보내 다시 연다. DocInfo 원시 바이트는 46차의 `expected_doc_info`와 전수 일치해야 한다. 두 카운터와 두 추가 레코드 외 기존 순서·레벨·길이·payload, 타 언어 슬롯과 기존 ID 모두 동일해야 한다. 본문 레코드에서는 대상 run의 구간/참조 전환에 필요한 모양 배열만 허용한다. `PARA_TEXT`와 무관한 원시 레코드는 정확히 비교한다. 위치 배열 또는 파생 레이아웃에서 예상 밖 차이가 나면 이유를 기록하고 허용 범위를 자동으로 늘리지 않는다.
4. 원래 열린 문서에서 `restore_checkpoint`를 한 번 호출한다. 이전 본문·유효 ID·원시/모델 지문과 동일 형식 직렬화에 정확히 돌아와야 한다. 원본 폐기 파일은 별도 경로에서 전후 바이트가 같아야 한다. 이 단계는 래퍼 체크포인트 복원을 확인하며 Win32 Undo 메뉴 확인은 후속이다.

이번에는 설계만 검토했다. 새 Rust 컴파일, 실행, 제품 메뉴 배선은 진행하지 않았다.

## 47차 시험 후보

감독 보고 기준으로 46차의 DocInfo 실제 writer 및 opaque/언어 순서 표적이 통과했다. 47차 후보는 시험 코드에서만 실제 CharShape를 적용하고, 별도 폐기 파일로 저장·재열기한다. 기존 `PARA_HEADER`의 CharShape 개수와 `PARA_CHAR_SHAPE`의 두 경계만 허용하며 나머지 본문 레코드는 전수 비교한다. 편집 전후 체크포인트를 각각 한 번 복원해 Undo와 Redo의 원시·모델 상태 및 직렬화를 비교한다. 예상 밖 레이아웃 변경이 나오면 실패를 그대로 보존한다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo -- --exact --test-threads=1
```

47차 후보를 작성한 작업트리에서는 컴파일하거나 실행하지 않았다.

## 47차 원인과 후속 대조

기준 `70dde698b`의 47차 원시 로그 SHA-256은 `9d7c22dbc7c09814127827822138f4597dad33cf302a0fcab14a84a8ec123563`이다. DocInfo 전수 비교는 통과했고, 본문은 375바이트와 12레코드 중 `PARA_LINE_SEG`의 payload 마지막 바이트만 0에서 128로 바뀌었다.

준비 엔진의 `apply_char_format_native`는 `font_ids` 속성이 들어오면 HWP 문단의 기존 LineSeg를 지우고 재조판한다. `reflow_line_segs_impl`은 원래 줄이 없으면 재생성 줄의 태그에 `TAG_IMPLEMENTATION_PROPERTY`(bit 31)를 넣는다. `serialize_para_line_seg`는 36바이트 행의 마지막 u32에 그 태그를 그대로 쓴다. 따라서 허용 차이는 이 합성 문단의 단일 36바이트 줄 레코드에서 원래 꺼져 있던 bit 31이 켜지는 경우로만 한정했다. 전체 본문 비교는 유지한다.

같은 HWP의 독립 무편집 열기와 래퍼의 동일 값 재적용은 원래 바이트를 요구한다. 기존 글꼴 ID로 직접 네이티브 서식을 호출한 대조군은 DocInfo 무변경과 본문 bit 31만 변경을 요구한다. 새 글꼴을 적용하는 본시험에는 기존 DocInfo 전수 비교와 저장·재열기, 체크포인트 Undo·Redo가 그대로 있다. 이 대조군과 수정 표적은 이번 작업에서 컴파일하거나 실행하지 않았다. 공개 HWP 경로 확대는 보류 상태다.

## 48차 이후 제품 연결 후보

기준 `351c059b266cbf092ea0dbdf3f8e11426ae8f558`에서 위 정확 래퍼 표적이 48차 공식 257 준비 엔진으로 통과했다는 감독 결과를 받았다. 이 후속 후보는 기존 대표 글꼴 적용 메뉴, 설정 재확인, 선택/문서 세대 및 편집 정책, 한 번의 편집 이력 기록을 재사용한다. HWP 추가는 한 페이지·한 구역·한 일반 본문 문단의 단일 기존 CharShape, 양옆이 라틴 알파벳이 아닌 완전한 ASCII 라틴 알파벳 run, 확인된 라틴 슬롯의 누락 선언 한 개로 제한한다. 타 언어 여섯 참조는 기존 CharShape와 같아야 한다.

원자 편집 안에서 HWP 사본을 내보내 재열고 DocInfo, 본문 전수, 추가 스트림, 페이지 수와 글자별 유효 모양을 확인한다. 본문에서 기존 모양 개수/런 경계와 단일 줄의 구현 속성 bit 31 외의 차이는 거절한다. 거절 시 복원으로 끝난다. 이 경계의 저장은 동형식 검증 사본이며 실제 원본 덮어쓰기는 기존 일반 저장 흐름에서 별도 사용자 동작이다.

위 래퍼 명령의 양성 분기는 공개 래퍼 메서드를 호출하며 부분 run, 선택에 포함된 비라틴 문자, 다른 슬롯 및 증표 누락을 거절하는 대조를 포함한다. 후속 실제 Windows 표적은 기존 `g113_representative_menu_only_adds_one_verified_hwpx_slot` 및 `representative_fonts_win32_preserve_selection_and_round_trip_both_formats`와 함께 확인한다. 보호 업무·특수영역은 기존 편집 정책·일반 본문 경계에서 거절되며 새 HWP 긍정 HWND와 보호/특수영역 음성 HWND는 이 후보에서 실행하지 않았다. 이 후보의 Rust 컴파일과 실행은 조율된 슬롯에 남아 있다.

## HWP 실제 메뉴 후속 시험

기준 제품 후보 `72e9e7497bce0eb437ae8a586d54c48320252617`. 실제 Win32 시험은 래퍼 표적과 동일한 기본 HWP 생성/본문 삽입 경로로 `한AB끝`을 만들고, 별도 합성 HWPX 표에서 확인한 TTF 종류를 격리 v2 설정에 저장한다. 메뉴는 TSF 선택 `1..3`을 통해 실제 `AB`에만 적용한다. 부분 `A`, 메뉴 취소, 현재 원본 소유 업무 루트 보호, 별도 HWP 표 셀은 거절 사례다. 승인 뒤 HWP 사본을 저장·재열어 라틴 선언 하나와 참조, 기존 여섯 슬롯·이웃·원문을 대조한다. 한 번 Undo 뒤 새 HWP 사본과 두 번째 Undo 무효, 각 원본 바이트를 확인한다.

Win32는 사용자 경로에서 확인 가능한 상태와 저장 결과를 비교한다. 정확 DocInfo/본문 원시 비교 및 태그 69의 단일 비트 제한은 같은 제품 메서드를 실행하는 위 래퍼 표적이 담당한다. HWPX 신규 슬롯과 기존 양형식 저장 회귀는 아래 기존 표적을 사용한다. 모두 이번 커밋에서 실행하지 않았다. 특히 격리 보호 적용·해제와 1×1 표 셀 클릭은 실행 결과가 필요하다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_latin_run -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native window::window_body_font::tests::g113_representative_menu_only_adds_one_verified_hwpx_slot -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native window::window_body_font::tests::representative_fonts_win32_preserve_selection_and_round_trip_both_formats -- --exact --test-threads=1
```

## 50차 보호 실패와 시험 프로필 보정

기준 `361fd559e94b245c20838f4c496e5d4ef5d7a63a`의 `build/nr26/batch50/approved-hwnd`에서 HWP 승인 표적은 101, 기존 HWPX 표적은 0이었다. HWP stderr SHA-256 `f794613f4cc97ce382bd60c0f96cfd8402de3ad8320c7d59b9c33274e3b7ba66`, stdout SHA-256 `0eee7ba4009372c321fea592b661c5ccbfa1448e60fbe8ba2998c968645ddfa7`. 원시 로그는 기존 작업트리에 보존했다.

실패 시료는 `load_view_profile`로 UI 프로필에만 폐기 경로를 넣었다. 시험 빌드의 `Preview::bind_workspace_edit_policy`는 같은 스레드의 `MACRO_TEST_PROFILE`이 없으면 파일을 정책에 바인딩하지 않는다. 제품 경로는 파일을 업무 정책에 바인딩하며 HWP/HWPX 모두 `record_optional_change`가 승인 후 체크포인트 직전에 같은 경로 잠금을 확보한다. 보호된 상태에서도 메뉴 확인과 그 외 기존 동작을 사용할 수 있으므로 제품 입구를 변경하지 않았다.

후속 표적은 폐기 프로필을 정상 파일 바인딩에 주입하고 실제 활성 Preview에서 `ProtectedDocument`를 직접 단언한다. 메뉴 전에 보호한 경우와 메뉴가 열린 뒤 타이머 콜백에서 보호하고 승인하는 경우 모두 이전 revision과 원본 바이트를 요구한다. 해제 후 같은 선택으로 양성 적용을 실행한다. 기존 HWPX 표적은 별도 대조군이다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_latin_run -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_font::tests::g113_representative_menu_only_adds_one_verified_hwpx_slot -- --exact --test-threads=1
```

수정된 표적은 Cargo 및 HWND 실행 대기다.

## 50차 donor transfer 회귀

`transfer_plain_ttf_body_fonts`는 `#[cfg(test)]` 전용 donor 도우미이며 편집기나 스타일 복사의 제품 호출자는 없다. 기존 HWPX 도우미는 새 HWP 대표 글꼴 계약을 가진 공개 래퍼 메서드에 위임하므로, HWP 입력에서 기존 `UnsupportedContent` 결과를 보장하지 못했다. 50차 로그는 정확한 오류 패턴 불일치까지만 보여 실제 반환값은 확인할 수 없다.

도우미의 HWPX 입력 제한을 명시했다. 기존 HWP 오류 종류, 열린 상태, 파일 바이트 단언은 유지한다. 별도로 같은 혼합 범위를 공개 대표 글꼴 메서드에 전달해 거절과 동일 상태를 단언한다. 좁은 라틴 양성·음성 및 원시 비교 표적은 그대로 유지한다. 본 커밋의 변경은 시험과 근거뿐이다.

50차 원시 로그는 `build/nr26/batch50`에 보존했다. 기존 transfer는 종료 101, SHA-256 `ee5bef734e474ec9510eba7fbc438455c557f9b7baefcf04883a1682369b0bad`. 제품 HWP raw exact는 종료 0, SHA-256 `f4b8c698029905b0f9fe9d36431903c3f7ac8924111688381df2590160ca8112`.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::tests::g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected -- --exact --test-threads=1
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo -- --exact --test-threads=1
```

## 51차 표 셀 HWND 대조

기준 `8b5c086309e9f2790765936cae7f613c56a3c880`. `build/nr26/batch51-popup-import/approved-hwnd`의 HWP 표적은 101이며 stderr SHA-256은 `3af62efd30bcafdaac0151294e1bdfde5cb90db64bed07228ff8072bcaa9adbb`이다. 보호 두 경우 및 일반 HWP 적용·저장·Undo 다음, 빈 셀의 중앙 클릭 뒤 셀 뷰가 활성화되지 않아 명령 전 사전 단언에서 멈췄다. 이 로그는 글꼴 명령의 표 셀 결과를 입증하지 않는다. 기존 HWPX HWND 표적은 종료 0이었다.

후속 시험은 실제 `AB`가 있는 표를 HWP로 저장·재열고, 해당 셀의 한 글자 뒤 캐럿을 공개 셀 resolver에서 구한다. 실제 페이지 번호를 확인하고 DPI·확대율·탭 높이를 반영한 클라이언트 좌표로 HWND의 마우스 메시지를 보낸다. 활성 셀의 저장 가능한 표 주소·행열·문단·바이트를 명령 전후 동일하게 단언한다. 기존 거절 알림, 리비전, 원본 바이트 단언은 유지했다. 정확 HWND 필터와 두 래퍼 필터는 위와 같다. 후속 Cargo 및 HWND 실행은 하지 않았다.

## 52차 문서 셀 지문 보정

기준 `e1ca498cff3b45d60174b1284f284ed38f0751ad`. `build/nr26/batch52-test-types/approved-hwnd/g113_representative_menu_adds_verified_hwp_latin_run.stderr.log`의 SHA-256은 `3e08f4e9bf4fc94a075e351601aa9538f953697d8fea330551a2a8c71637fd6b`이다. HWP 표의 재열기, AB 읽기 및 캐럿 계산 다음, 글꼴 명령 전에 `InvalidEntry`가 발생했다. 전역 글꼴 설정 저장소는 문서별 셀 지문을 발급하지 않는다.

후속은 기존 셀 선택 저장 시험처럼 활성 폐기 업무 ID와 실제 HWP 파일의 정규 경로로 `ViewPreferencesStore::open_document`를 열고 동일 파일 바이트에 결속된 지문을 얻는다. 실제 HWND 클릭 및 명령 전후 셀 위치와 기존 거절·리비전·원본 바이트 단언을 유지한다. 정확 필터는 위와 같으며 이 수정의 Cargo/Win32 실행은 보류했다.

## 53차 직접 셀 입력 포인터 대조

기준 `33ec7629acb37578e5093483dfadf85582c51539`. `build/nr26/batch53-test-type/approved-hwnd/g113_representative_menu_adds_verified_hwp_latin_run.stderr.log` SHA-256 `5f583704964c882ec9ca87bc9b1f98892ac87454de12d2d19b169b531846f862`. 53차는 문서 지문을 통과한 뒤 782행의 `cell_view_active()`에서 종료 101이었다.

제품 포인터는 직접 편집 가능한 텍스트 셀을 맞히면 `set_cell_selection`으로 직접 셀 포커스를 설정하고 별도 셀 뷰를 지운다. 이 두 상태는 다르다. 후속 표적은 실제 셀 주소와 바이트 1을 공개 hit-test로 먼저 확인하고, HWND 클릭 뒤 `cell_has_focus()`와 정확 문서별 셀 위치를 모두 요구한다. 공용 `ClientPoint::visible_page_point`와 `on_page_below`를 사용하며, 제품 `update_pointer`가 빼는 문서 왼쪽 inset을 HWND 좌표에 더하고 탭 높이도 반영한다. 글꼴 명령 후에도 같은 위치, 기존 리비전, 거절 문구와 원본 바이트를 확인한다. 제품 코드와 기존 보호·적용·저장·Undo 대조는 그대로다.

정확 HWND 필터는 위의 `window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_latin_run`과 기존 HWPX 대조다. 새 Cargo와 HWND는 실행하지 않았다.

## 한글 단일 run 독립 래퍼 표적

기준 `6b24c9fda`. 54차 라틴 HWP 실제 메뉴·보호·표 셀, HWPX 대조와 원시 래퍼 통과 이후 추가한 시험 전용 후보이다. 현재 제품 한글 거절의 무변경을 먼저 단언하고, 합성 HWP `A한글B`의 UTF-8 `1..7`에 대해서만 시험 내부에서 슬롯 0의 TTF 하나를 추가한다. 라틴의 기존 공개 적용 및 음성 표적은 같은 정확 필터에 남아 있다.

두 시험은 독립 원시 비교를 공유한다. DocInfo는 기존 모든 레코드 및 다른 여섯 언어를 유지하고 허용 카운터와 FACE_NAME/CharShape 삽입만 비교한다. BodyText는 모양 구간과 단일 PARA_LINE_SEG bit 31만 허용한다. 미편집과 동일 ID 재조판, 양쪽 이웃, 원본 바이트, 저장·재열기 및 체크포인트 Undo/Redo를 비교한다. 원시 비교에 실패하면 스트림·첫 레코드/태그·payload 바이트를 출력한다. Hangul 시료에서 다른 조판 필드가 바뀌는지 아직 실행하지 않았으므로 제품 지원은 그대로 유지한다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp_proof::g113_hwp_single_hangul_run_font_roundtrip_and_checkpoint_undo -- --exact --nocapture --test-threads=1
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo -- --exact --nocapture --test-threads=1
```

## 한글 대표 글꼴 제품 후보

기준 `7414655f3`. 56차 통과 시험 `184e25aea`와 범위 복제 보정 `c3b3ebf10`을 이식했다. 한글 HWP는 `FontContext`에서 슬롯 0에 완성형 음절 U+AC00–U+D7A3의 완전한 run 하나만 허용한다. 연결된 자모는 run 경계를 끊지 않으며 선택 안의 자모, 다른 스크립트, 부분 run은 거절한다. 기존 HWP 라틴 슬롯 1과 HWPX 지원 조건을 유지한다. 원시 DocInfo/본문 전수 비교, 태그 69 bit 31, 나머지 슬롯·원래 레코드·이웃·동형식 저장 후 재열기와 보호 흐름은 같은 검증기를 사용한다. 한글 래퍼 표적은 이번 후보부터 공개 제품 메서드를 호출한다.

양형식 격리 HWND는 한글 `A한글B`의 실제 대표 메뉴, 정상 적용, 메뉴 취소, 사전/승인 중 보호, HWP 부분 run과 HWPX 선택 없음, 셀 거절, 한 Undo·Redo, 이어쓰기와 새 사본 재열기 및 원본 바이트를 대조한다. 기존 라틴 HWND 및 HWPX 대표 슬롯 표적은 그대로 남아 있다. 이번 제품 후보를 컴파일하거나 실행하지 않았다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp::g113_hwp_hangul_context_rejects_non_composed_letters -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_hangul_run -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_font::tests::g113_representative_menu_adds_verified_hwpx_hangul_slot -- --exact --test-threads=1
```

한글·라틴 제품 래퍼의 정확 원시 표적과 기존 HWP/HWPX 메뉴 대조 필터는 위 절에 있다.

## 58차 이어쓰기 캐럿 확인

기준 `9ce13f42c085d67a836e720c5dd1ba8d71dafde9`. `build/nr26/batch58-result-fix/approved-hwnd`의 HWP/HWPX Hangul 표적은 모두 스타일 적용·저장/재열기·Undo/Redo 뒤 이어쓰기에서 `A한글ZB`와 `A한글BZ`의 차이로 종료 101이었다. HWP stderr SHA-256 `b3bdafbacfae590f9730bdaf40a0f15ab7454d93248a7516dbaf82d638c12a84`, HWPX stderr SHA-256 `16b28fc664627199445d8ba370b0343a3390791141935ad1486592e132598754`.

`body_selection_edge_key`는 Shift+End에서만 시각 줄 끝 선택을, Ctrl+Shift+End에서 문서 끝 선택을 처리한다. 시험에서 보낸 무수정 End는 현재 본문 이동 키가 아니다. 저장 결과는 삽입 시점이 B 앞 UTF-8 바이트 7이었음을 보여주며, Redo 직후 anchor 값은 원시 로그에 없었다. 후속은 그것을 출력한다. 공개 오른쪽 방향키 이동을 사용하고, 논리 문단 끝 UTF-8 바이트 8과 선택 anchor 없음, 같은 본문 문단을 삽입 직전에 단언한다. 기대 문자열과 보호·셀·원본·라틴 대조를 유지했다. 제품 키 동작은 변경하지 않았으며 정확한 두 메뉴 표적은 위와 같다. 이번 보정본은 컴파일하거나 실행하지 않았다.
