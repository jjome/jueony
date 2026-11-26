# NR-22 R07 · 두 미저장 탭과 저장본 한 건의 혼합 인용

기준 `02cceefb03be4093249b834f51c2cdedea11e0d8`. 로컬 1819 및 OpenAI Responses 일반 참고 요청에서 같은 업무의 단일 연결 폴더에 속한 세 HWP/HWPX를 명시 선택한 경우를 지원한다. 두 파일이 활성/비활성 dirty 탭과 각각 정확히 일치해야 한다. 세 번째 파일은 기존 디스크 검색 작업자로만 읽는다. 열린 자료의 메모리 색인 두 개와 디스크 색인은 별개이며, 원래 파일 선택 순서대로 정확 문자열 결과 최대 64건을 표시한다. 추가 dirty 파일이 열려 있으면 기존 거절을 유지한다.

검색 완료와 발췌 선택에서 두 탭의 증명과 저장본의 파일 ID·SHA·프로필·업무 리비전을 유지한다. 디스크 파일 ID가 열린 두 파일 ID 중 하나와 같으면 결과를 버린다. 저장본 원문은 승인 검증 때 기존 한도 안에서 재확인한다. 별도 발췌 동의가 끝난 뒤 어느 한 탭의 조회가 실패하거나, 탭 역할·리비전·원본·업무 또는 세 번째 원본이 바뀌면 승인 소비를 거절한다. 전송 DTO는 선택한 단일 색인의 주소·UTF-8 범위·발췌만 갖는다. 단일/두 dirty/clean 및 기존 디스크 분기와 편집 요청을 확대하지 않았다.

16차 통합 `d2197995e7e21c08bdb064f797db14631a4104eb`의 Windows GNU Rust 1.93.1, 고정 256패치 `2d33cc40da36477e` 라이브러리 및 의존성을 읽기 전용으로 사용했다. 해당 통합과 제품 기준 사이 앱 소스·래퍼 소스·Cargo.lock 차이가 없음을 확인했다. 정확 후보 소스에 격리/루프백 두 기능의 `rustc --test --emit=metadata` 실행, 종료 0·오류 0·경고 44. 로그 `build/nr22-r07-three-source/editor-final-type.log` SHA-256 `2BECC6A1EC22C2DFB8C2CCE940C169D71FAD7FC198C9ADAD605C0299FB76311B`.

소형 실행기는 생산 승인 모듈을 직접 포함했다. `companion.exe dirty_pair_disk_companion_rejects_replacement_and_changed_workspace --nocapture --test-threads=1`에서 1건 통과, 실패 0건. 정상 증명, 동일 바이트 다른 파일 교체 거절, 다른 저장소 핸들에서 업무 전환한 뒤 이전 증명 거절, 파일 바이트 보존을 확인했다. `build/nr22-r07-three-source/companion-test.log` SHA-256 `7758A164AC654D81C77455E3A164FBB842D0AA4E3DD4C9795C3740D1F1084684`.

추가 Win32 필터는 세 행 각각의 승인 데이터 한 건, 비선택 저장 파일/비활성 dirty 원본 교체 및 동의 중 활성 리비전 변경의 무전송을 단언한다. 이 표적은 타입 확인까지 실행했다. 창 닫힘과 별칭은 코드 가드 수준이며 새 GUI 링크·HWND·localhost 실행, 운영 모델·키·사용자 자료는 사용하지 않았다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_local_two_dirty_and_one_saved_reference_require_all_originals -- --ignored --test-threads=1 --nocapture
