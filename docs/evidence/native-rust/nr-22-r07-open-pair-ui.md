# NR-22 R07 · 열린 문서와 닫힌 문서 두 건의 검색·승인

기준 `aecf67e661ae14c7922223af8ec1663d8532f2c5` (`d436c6ad5`와 OpenAI 후보 이식 포함). 로컬 메뉴 1819와 공식 OpenAI의 일반 참고 요청에서, 같은 연결 폴더의 HWP/HWPX 두 건 중 하나가 같은 업무의 수정된 활성 탭일 때 두 자료를 한 목록에서 검색한다. 기존 디스크 작업자에는 닫힌 파일 한 건만 전달한다. 열린 쪽은 요청 당시 편집기의 제한된 메모리 색인을 사용한다. 두 결과는 원래 선택 순서, 별도 열린/저장 표지, 색인 ID·문단/셀 주소·UTF-8 범위를 유지하며 합쳐서 최대 64건이다. 이 분기는 명시 문자열 검색과 수동 갱신을 제공한다. 기존 단일 자료, Office 혼합, 다중 디스크 및 편집 진입점은 원래 분기를 탄다.

디스크 작업자의 파일 핸들을 유지한 상태에서 게시 직전에 업무·요청 세대와 열린 탭·리비전·정규 경로·파일 ID/SHA를 확인한다. 파일 ID가 같은 별칭은 거절한다. 다른 파일 바인딩 탭에 미저장 변경이 있거나 다른 탭에도 선택한 원본 경로가 열려 있으면 이 좁은 분기를 중단한다. 선택 후 열린 발췌는 열린 승인 포트로, 닫힌 발췌는 기존 디스크 승인으로 넘긴다. 닫힌 것을 승인할 때는 열린 탭의 동일 요청 증명도 다시 검사한다. 결과에는 선택한 발췌 하나만 들어가며 편집이나 파일 쓰기는 없다. 두 자료 분기의 열린 원본 검증은 명시 검색 게시/검토 중 UI에서 기존 제한된 파일 읽기를 수행한다. 자동 감시와 원본 열기 버튼은 이 분기에 추가하지 않았다.

공식 256패치 의존성을 읽기 전용으로 재사용하고 기존 호환 소스에 변경 모듈을 적용했다. Windows GNU `rustc --test --emit=metadata`의 네이티브 격리·루프백 기능에서 오류 0건, 경고 42건. 호환 라이브러리와 독립 `reference_open_snapshot` 시험만 소형 실행기로 링크했다. 3건 통과, 0건 실패. 동명 두 자료가 같은 로컬 ReferenceId·발췌·좌표를 가져도 색인 출처는 다르고 교차 선택/승인은 거절됐다. 두 원본 보존, 조회 범위, 리비전·탭·동일 바이트 교체의 기존 포트 검증도 유지했다.

`native_local_open_reference_pair_keeps_selected_source_through_approval`은 실제 1819에서 두 행을 각각 선택해 한 건만 localhost로 보내고, 닫힌 파일 교체 및 열린 리비전이 바뀐 닫힌 자료 승인에서 0접속을 검사한다. 이번 실행은 이 HWND/localhost 표적의 타입까지만 확인했다. 새 GUI 링크, HWND 실행, 운영 제공자·계정·파일 사용은 없었다.

- `build/nr22-r07-win32/open-pair-port.exe --nocapture --test-threads=1`. 로그 SHA-256 `02B1B11805BF99D758E5AD4424168C70BC317EE0AF662EE2560077253A09E62A`.
- `build/nr22-r07-win32/editor-open-pair-type.log` SHA-256 `01D620EC4EFF1F298FBC495D7CDE2A3CBA8C1514E2DEFB738EEA4D12A7111AAD`.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_local_open_reference_pair_keeps_selected_source_through_approval -- --ignored --test-threads=1 --nocapture
