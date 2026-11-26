# NR-22 N034 · 일련번호 날짜 셀의 읽기 전용 원본

기준 `4a9c0fdbcff8ed39c5dc4e306d5d6b19405e0921`. 기존 [HWP/HWPX 평면 표 설치 검수](nr-22-n034-a3b1c564-installed-table-numbers.md)는 비슷한 금액을 배제하고 정확한 표 셀을 확인했다. [XLSX 날짜 서식](nr-22-n034-xlsx-date-style.md)은 검색·인용·승인을, [XLSX 원본 확인](nr-22-n034-excel-original-preview.md)은 텍스트 값이 중복된 셀의 읽기 전용 표시를 각각 검수했다.

두 경계가 만나는 날짜 셀 사례를 기존 `excel_builtin_date_display_remains_bound_to_the_serial_cell`에 추가했다. 동일 직렬값을 가진 일반 셀이 함께 있어도 선택한 `일정!A12` 원본이 1900·1904 기준별 ISO 날짜를 반환해야 한다. 실제 파일을 옆 경로에 보존하고 기존 주소에 바이트가 같은 별도 파일을 두면 이전 원본 바인딩이 거절되어야 한다. 두 파일의 바이트도 검사한다. 합성 XLSX 및 기존 앱 원본 포트만 사용하며 생산 코드는 바꾸지 않았다.

`git diff --check` 통과. 전용 작업트리와 원래 저장소의 문서화된 날짜·원본·파일 ID 시험 바이너리 경로를 확인했으나 파일이 없었다. 동시 대형 링크 제한에 따라 신규 테스트의 타입 검사와 실행은 보류했다. 이전 기준에서 통과한 표적을 추가 단언의 실행 결과로 세지 않았다. 오프라인 Windows 캐시와 링크 슬롯이 확보되면 아래 한 표적만 실행한다.

```powershell
cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native excel_builtin_date_display_remains_bound_to_the_serial_cell -- --test-threads=1 --nocapture
```
