# NR-22 N034 · 일련번호 날짜 셀의 읽기 전용 원본

기준 `4a9c0fdbcff8ed39c5dc4e306d5d6b19405e0921`. 기존 [HWP/HWPX 평면 표 설치 검수](nr-22-n034-a3b1c564-installed-table-numbers.md)는 비슷한 금액을 배제하고 정확한 표 셀을 확인했다. [XLSX 날짜 서식](nr-22-n034-xlsx-date-style.md)은 검색·인용·승인을, [XLSX 원본 확인](nr-22-n034-excel-original-preview.md)은 텍스트 값이 중복된 셀의 읽기 전용 표시를 각각 검수했다.

두 경계가 만나는 날짜 셀 사례를 기존 `excel_builtin_date_display_remains_bound_to_the_serial_cell`에 추가했다. 동일 직렬값을 가진 일반 셀이 함께 있어도 선택한 `일정!A12` 원본이 1900·1904 기준별 ISO 날짜를 반환해야 한다. 실제 파일을 옆 경로에 보존하고 기존 주소에 바이트가 같은 별도 파일을 두면 이전 원본 바인딩이 거절되어야 한다. 두 파일의 바이트도 검사한다. 합성 XLSX 및 기존 앱 원본 포트만 사용하며 생산 코드는 바꾸지 않았다.

`git diff --check` 통과. 전용 작업트리와 원래 저장소의 문서화된 날짜·원본·파일 ID 시험 바이너리 경로를 확인했으나 파일이 없었다. 동시 대형 링크 제한에 따라 신규 테스트의 타입 검사와 실행은 보류했다. 이전 기준에서 통과한 표적을 추가 단언의 실행 결과로 세지 않았다. 오프라인 Windows 캐시와 링크 슬롯이 확보되면 아래 한 표적만 실행한다.

```powershell
cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native excel_builtin_date_display_remains_bound_to_the_serial_cell -- --test-threads=1 --nocapture
```

## 재사용 캐시의 Windows 실행

Rust 1.93.1 Windows GNU와 공식 패치 256개 엔진 `2d33cc40da36477e`의 기존 배포 라이브러리 `libjueony_editor_native-06b64668fe29fb52.rlib`를 읽기 전용 재사용했다. 배포 영수증의 소스는 `035377f54c8a857992cfcb07060d5c0ed75fd1b6`이고 Cargo.lock 해시가 일치했다. 그 기준과 `4a9c0fdbc` 사이의 XLSX 판독기·일시 참조·업무 저장소·합성 fixture를 `git diff --exit-code`로 대조해 차이 없음을 확인했다.

전체 앱 대신 기존 `excel_fixture.rs`와 `ExcelReference::attach_linked` → `cite_cell` → `bind_original` → `ExcelOriginal::open`을 사용하는 독립 시험을 `rustc --test --emit=metadata`로 타입 검사하고 소형 실행 파일만 링크했다. `build/nr22-n034-date-original/probe.exe --nocapture --test-threads=1`에서 1건 통과, 실패 0건. 두 날짜 체계 모두 B12의 원시 저장값 61과 A12의 날짜 표시를 대조하고, 원본 열기와 승인 소비가 성공한 뒤 동일 바이트의 별도 파일로 교체하자 기존 원본 열기가 거절됐다. 원본 및 대체본 바이트는 보존됐다.

- 독립 하니스 `build/nr22-n034-date-original/probe.rs` SHA-256 `DA8DD34FCF06EC90EAFD255372F4305FECC04842BF9AF2C992419D87B1BB9A27`.
- 실행 로그 `build/nr22-n034-date-original/test.log` SHA-256 `1C57F243A9E99C7A864E2DBDCDB30C397B97BC7899D34D5D988391CD5B72FC49`.

앱 시험의 `Sources::search` 및 HWND를 포함한 전체 표적은 이번에 타입 검사하거나 실행하지 않았다. 위 실행은 추가 단언과 같은 공개 원본 포트의 근거다.

## 앱 테스트 소스의 타입 검사

`035377f54`의 앱 소스를 독립 폴더에 펼쳐 후보 시험 파일 하나만 복사했다. 복사본 blob은 `ff9e29481d7278266ebdd4984ca9b4016fa129c5`로 후보 HEAD와 같다. 두 기준 사이 앱 소스 차이는 R08의 `view_preferences.rs`와 `window_chat_pane.rs` 두 파일이며, 패치 전 N034 시험 파일은 동일했다.

해당 배포 캐시의 라이브러리와 의존성을 읽기 전용으로 재사용해 복사본 `src/main.rs`에 Windows GNU `rustc --test --emit=metadata`를 실행했다. 종료 코드 0, 오류 0, 경고 30건. 실행 파일 링크와 HWND 재실행은 하지 않았다. 이전 절의 독립 실행 검증에 더해 후보 시험의 새 단언이 호환 스냅샷의 앱 테스트 안에서 타입 검사됨을 확인했다.

로그 `build/nr22-n034-date-original/editor-035377f54-type.log` SHA-256 `A2ED6E96B0A935A3C083167D4DA99BD475CC3CCE631D2C5313507243EDE5D1B1`.
