# NR-22 N034 · XLSX 날짜 서식과 셀 출처

기준은 57d8006c00e8b16fb3ef9f41297d2090a333b1fd다. XLSX 판독기는 통합 문서에서 연결한 내부 스타일 파트를 기존 XML 크기 한도 안에서 읽는다. 숫자 셀의 스타일이 기본 제공 날짜 서식 14를 가리키고 날짜를 정수 일련번호로 해석할 수 있으면 검색과 미리보기에 ISO 날짜를 사용한다. 인용은 원래 시트와 A1 주소를 유지하며, 범위는 표시용 ISO 문자열의 UTF-8 바이트를 가리킨다. 원본 열기에 쓰는 바이트와 승인 시 확인하는 지문은 저장한 XLSX에 대한 것이다.

[합성 XLSX 검사](../../../apps/editor-native/src/reference_office_selection_tests.rs)는 같은 61을 날짜 셀 A12, 일반 셀 B12, 사용자 지정 서식의 C12, 날짜 서식 적용을 끈 D12에 저장한다. 날짜 검색 결과·미리보기·승인은 A12를 가리킨다. 일반·사용자 지정 셀의 값은 61이다. 1900 기준 59·60·61과 1904 기준 0·59·60·61, 소수 61.5도 대조한다. 1900 기준의 가상 윤일 60은 원시 값으로 유지한다.

검증된 준비 엔진 51a97fdb577378f1과 Windows GNU 오프라인 의존성이 있는 환경에서 재현한다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n034-date-style/cargo-target --bin jueony-editor-native reference_selection_dialog::office::tests -- --test-threads=1 --nocapture

ISO 날짜는 로캘별 Excel 표시 문자열과 다를 수 있다. 사용자 지정 날짜 표기와 다른 기본 제공 서식, 시간 포함 일련번호, 수식은 이번 지원 범위 밖이다. 검증 범위는 앱 내부 결과 행, 미리보기, 승인 및 원본 반환이다.

2026-11-25 Windows GNU Rust 1.93.1에서 준비 엔진의 패치 254개를 대조하고 고정 엔진과 로컬 캐시로 래퍼·앱 테스트를 빌드했다. 실행 명령은 아래와 같다.

    build/nr22-n034-date-style/office-tests.exe reference_selection_dialog::office::tests --test-threads=1 --nocapture

신규 날짜 검사와 기존 검사 두 건, 총 3건 통과. Poppler가 필요한 혼합 자료 검사는 제외했다. 실행 로그 build/nr22-n034-date-style/test.log 의 SHA-256은 89adde66e0e98815fa5ef52318276e70fbbd6cbdc2ba66a98bc604742ee5ce65 이다. 실제 Excel, 실제 화면 입력, 공급자 전송은 실행하지 않았다.
