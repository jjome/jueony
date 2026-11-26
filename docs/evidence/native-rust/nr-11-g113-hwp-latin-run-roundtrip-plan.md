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
