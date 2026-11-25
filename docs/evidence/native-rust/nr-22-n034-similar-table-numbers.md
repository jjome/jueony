# NR-22 N034 비슷한 표 숫자와 정확한 인용

기준은 `deca2c3cd1c7616d444bedef3291340515f5f5d1`이다. 기존 리터럴 검색은 표 셀의 `147,500원`이나 `47,500.50원`에서도 `47,500` 부분 문자열을 인용했다. ASCII 숫자 및 쉼표·마침표만으로 구성된 검색어는 표 셀에서 숫자 경계를 확인한다. 숫자와 직접 인접하거나 쉼표·마침표로 이어진 숫자는 같은 값의 일부로 취급한다. 한글 단위 뒤까지 자동으로 포함하지 않으며 본문 리터럴·질문 순위·업무 권한과 인용 좌표 형식은 기존 경로를 사용한다.

기존 양형식 합성 연결 자료 회귀에 두 인접 오답 셀을 추가했다. HWP/HWPX 테스트는 기존 정확 셀의 행·열과 UTF-8 범위, 동일한 본문 값, 미선택 자료의 읽기 제한 및 미리보기를 확인한다. Windows GNU 환경에서 고정 엔진과 기존 캐시를 사용할 때 실행할 표적은 다음과 같다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_numeric_citations_preview_the_exact_body_or_cell_in_both_formats
```

제품의 숫자 경계 함수와 Rust 테스트를 그대로 추출해 기존 Rust 1.93.1 Windows GNU로 오프라인 링크했다. `build/n034-numeric-deca/number.exe --nocapture` 결과는 표적 1건 통과, 실패 0건이다. 로그는 같은 디렉터리의 `test.log`에 있다. HWP/HWPX 엔진을 통과하는 연결 자료 회귀와 설치 UI는 이번 차수 미실행이다.

후속은 ASCII 하이픈(-)과 U+2212(−) 단독 음수를 양수 조회에서 제외한다. 명시적으로 음수를 입력한 경우 원문 부호를 그대로 대조한다. 부호 포함 경계 표적 1건 통과, 로그 build/n034-numeric-deca/signed-test.log. 양형식 연결 표적은 미실행이다.
