# NR-22 R07 · 명시 선택한 두 미저장 참고 탭

제품 기준 `6c5bb4cdea3fc75b03aeebc574909e01a8ee0464`, 소유권 선행 후보 `efe22b0f7bae3951937480f450dc09190c20b1b5`. 일반 OpenAI Responses 및 로컬 1819의 참고 자료 선택에서 같은 연결 폴더의 HWP/HWPX 두 경로가 각각 현재 활성 dirty 탭과 유일한 비활성 파일 바인딩 dirty 탭에 정확히 맞을 때만 연다. 프로필·업무·파일 ID·정규 경로·편집기·문서 리비전의 쌍을 메모리에 보관하고 선택 순서대로 최대 64개의 정확 문자열 결과를 표시한다. 같은 파일 ID·정규 경로 또는 다른 업무의 쌍은 허용하지 않는다.

검색 게시, 발췌 표시와 명시 승인 소비 때 두 탭을 함께 재검증한다. 어느 탭이든 닫히거나 역할·리비전·파일 지문·업무 범위가 바뀌면 기존 인용을 사용하지 못한다. 승인은 선택된 한 색인과 정확한 문단/셀 주소·UTF-8 범위에만 해당한다. 기존 단일 자료, clean 탭, 다중 저장 자료 분기와 편집에는 변경이 없다. 두 dirty 탭과 추가 닫힌 자료를 같은 결과로 검색하는 동작은 이 후보에 포함되지 않는다.

Windows GNU 소형 시험 `approval_of_one_dirty_reference_requires_both_file_and_editor_proofs`는 실제 새 포트와 합성 HWP/HWPX로 실행했다. 1건 통과, 실패 0건. 같은 발췌·범위의 교차 승인 거절, 정확한 선택 한 건, 비선택 쪽 파일의 동일 바이트 교체·리비전 변경 시 선택 쪽 승인 거절, 원본 바이트 보존을 확인했다. 로그 `build/nr22-r07-dirty-pair/test.log` SHA-256 `A4A032106443BFD2BC7A1769D49257B2C167340312956650A9EB214DAB0F7487`.

정확 후보 Win32 소스를 기존 14차 `4c9b407dd`의 기능 활성 라이브러리와 직접 의존성으로 타입 검사했다. 제품 기준과 14차 사이 앱·래퍼 소스 및 Cargo.lock에 차이가 없음을 Git으로 확인했다. 기존 라이브러리의 재노출과 새 참조 모듈만 담은 메타데이터를 사용했으며, 후보 앱과 격리/루프백 테스트 소스에 `rustc --test --emit=metadata`를 실행했다. 종료 0, 오류 0, 경고 44. 로그 `build/nr22-r07-dirty-pair/editor-type.log` SHA-256 `3AFEDED6ED6450A9E6ADB16AD6B3DADC311268C9C3F4F63CF19F133E7932A77E`.

Win32/localhost 양형식 관통 연결, 파일 교체 및 활성 리비전 변경 무전송은 아래 합성 표적의 타입만 확인했다. 탭 닫힘과 별칭·업무 전환은 소스 가드 검토까지다. GUI 링크, 운영 모델, 키, 사용자 프로필은 사용하지 않았다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_local_reference_pair_with_two_dirty_tabs_sends_only_the_selected_snapshot -- --ignored --test-threads=1 --nocapture

독립 시험은 같은 Cargo 옵션에서 `--test reference_dirty_pair`를 사용한다.
