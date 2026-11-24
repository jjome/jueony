# NR-22 G084 · 검색 범위와 읽기 비용

기준은 9efc550d98d41ecabf23e64c9c6795ff9807674a이다. [정규 검사](../../../apps/editor-native/src/reference_native_selection.rs)는 같은 한글·이모지 문자열을 업무 A의 선택·미선택 파일과 업무 B의 동명 파일에 저장한다. 정확 문자열과 반복 질문은 지정한 파일에서만 인용을 반환한다. 누락된 선택 파일은 결과에서 빠지고, 선택 파일이 그대로면 반복 질문의 인용은 동일하다.

전경 검색 한 번마다 선택한 두 경로의 원본을 재확인한다. 한 번의 정확 검색과 두 번의 질문 검색에서 총 여섯 번 읽기를 시도했다. 이 중 세 번은 누락 파일 시도다. 해시가 같으면 추출을 재사용하지만 읽기 자체는 생략하지 않는다. 저장소 범위를 벗어나거나 잘못된 질의는 자료를 읽기 전에 거절한다. 타 색인의 인용은 자료 번호가 우연히 같아도 미리보기 원본 읽기 전에 거절한다. 수정 전에는 원본 읽기 횟수가 기대한 9회보다 1회 많았다.

기존 N033의 질문 순위 점수는 변경하지 않았다. N035의 해시 재확인, 잠금·삭제 시 철회와 승인 중 업무 전환, 원본 변경 시 인용 승인 거절은 동반 시험으로 실행했다.

검증은 Windows GNU Rust 1.93.1에서 현재 검색·승인 모듈을 기존 통합 캐시 라이브러리에 링크한 표적 하니스다. 캐시 기준 61e6d138과 배정 기준의 참고 색인·질문 순위·업무 저장소 소스에 차이가 없음을 확인했다. 전체 최신 앱 재빌드, 실제 대화상자, 모델 호출은 실행하지 않았다. 전체 앱에서 재현하려면 아래 정규 검사를 사용한다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-g084/cargo-target --bin jueony-editor-native linked_search_limits_unicode_queries_and_reads_to_selected_sources -- --test-threads=1 --nocapture

표적 하니스 g084.exe --test-threads=1 --nocapture: 6건 통과. 수정 전 5건 통과, 읽기 횟수 검사 1건 실패.

- 실행 로그 build/nr22-g084/test.log · SHA-256 4A0BE53E4695CDAD40939601F3644677747AFF501300D79E13782D5C55620B7D
- 재현 로그 build/nr22-g084/before-preview-fix.log · SHA-256 491951F78ABE299A72A34EDAB8DD849BFA54FD6B47C68985A7B31EDE107439BE
