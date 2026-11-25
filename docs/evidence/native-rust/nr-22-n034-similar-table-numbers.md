# NR-22 N034 비슷한 표 숫자와 정확한 인용

기준은 `deca2c3cd1c7616d444bedef3291340515f5f5d1`이다. 기존 리터럴 검색은 표 셀의 `147,500원`이나 `47,500.50원`에서도 `47,500` 부분 문자열을 인용했다. ASCII 숫자 및 쉼표·마침표만으로 구성된 검색어는 표 셀에서 숫자 경계를 확인한다. 숫자와 직접 인접하거나 쉼표·마침표로 이어진 숫자는 같은 값의 일부로 취급한다. 한글 단위 뒤까지 자동으로 포함하지 않으며 본문 리터럴·질문 순위·업무 권한과 인용 좌표 형식은 기존 경로를 사용한다.

기존 양형식 합성 연결 자료 회귀에 두 인접 오답 셀을 추가했다. HWP/HWPX 테스트는 기존 정확 셀의 행·열과 UTF-8 범위, 동일한 본문 값, 미선택 자료의 읽기 제한 및 미리보기를 확인한다. Windows GNU 환경에서 고정 엔진과 기존 캐시를 사용할 때 실행할 표적은 다음과 같다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_numeric_citations_preview_the_exact_body_or_cell_in_both_formats
```

제품의 숫자 경계 함수와 Rust 테스트를 그대로 추출해 기존 Rust 1.93.1 Windows GNU로 오프라인 링크했다. `build/n034-numeric-deca/number.exe --nocapture` 결과는 표적 1건 통과, 실패 0건이다. 로그는 같은 디렉터리의 `test.log`에 있다. HWP/HWPX 엔진을 통과하는 연결 자료 회귀와 설치 UI는 이번 차수 미실행이다.

후속은 ASCII 하이픈(-)과 U+2212(−) 단독 음수를 양수 조회에서 제외한다. 명시적으로 음수를 입력한 경우 원문 부호를 그대로 대조한다. 부호 포함 경계 표적 1건 통과, 로그 build/n034-numeric-deca/signed-test.log. 양형식 연결 표적은 미실행이다.

## 통합 기준의 HWP/HWPX 엔진 및 색인 표적

기준 `8045777cdf495aa4f3037268ae807ba5ffde2cd3`. 기존 256패치 Windows 캐시의 실제 엔진으로 현재 양형식 회귀의 합성 문서를 HWP와 HWPX로 각각 저장했다. 승인된 업무의 연결 폴더에서 각 파일을 다시 열고 현재 기준의 `reference_index.rs`를 그대로 컴파일한 독립 하니스에서 조회했다. 두 형식 모두 양수의 본문 및 표 셀 행·열과 UTF-8 발췌가 일치했고, 유사 금액과 음수는 양수 결과에서 제외됐다. 명시한 두 음수는 각각의 셀에 일치했고 질문 순위의 첫 근거도 원래 셀이었다. 연결 원문의 전후 바이트가 일치했다.

`build/n034-exact/harness.exe linked_numeric --test-threads=1 --nocapture`는 1건 성공, 0건 실패, 4건 필터링, 0.08초였다. 같은 경로의 `harness.rs`는 기존 양형식 회귀에서 Win32 위치 표시와 UI 선택 래퍼를 제외하고 직접 색인 조회로 연결했다. 하니스 SHA-256 `0280febf3dd86eb3c71525d0b9e24141f369ad55efad4a2e5ba95ba898932b8e`, `test.log` SHA-256 `e5489a7f2b91754f619bc025b0d7b1491951da0f1366363cba316b3a1d807359`. 엔진 재빌드, 전체 앱 링크, 설치 UI 및 `NativeSources` 전체 회귀 실행은 이번 차수에 포함되지 않았다.
