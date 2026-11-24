# NR-22 N034 · 검색 당시 원본의 Windows 파일 ID 보존

기준은 224253fd3294c15a5c3e3b136e563230803a50c9다. 연결 HWP/HWPX 검색과 XLSX 첨부가 같은 읽기 전용 Windows 핸들에서 파일 ID와 원문 바이트를 얻는다. 결과의 미리보기와 원본 바인딩은 검색에서 얻은 ID와 SHA-256을 모두 확인한다. 새로 검색하면 교체한 파일은 새 출처로 반영된다. 업무·채팅 범위와 상대 경로 검사는 기존 경계를 사용한다.

합성 Win32 검사에서 조회 후 첫 행 선택 전에 원본 파일을 같은 디렉터리의 다른 경로로 보존하고, 이전 위치에 동일 바이트의 새 파일을 썼다. 세 형식 모두 원본 확인과 인용 선택이 비활성화되는 것을 검사한다. 본래 파일을 되돌리면 동일 결과를 선택할 수 있다. 이전의 내용 변경, 선택 후 경로 교체, HWP/HWPX 잠금과 업무 전환 검사도 같은 그룹에서 실행한다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native reference_selection_dialog:: -- --test-threads=1 --nocapture

합성 문서와 폐기 프로필만 사용한다. 외부 애플리케이션, 실제 모델 및 물리 입력은 범위 밖이다.

Windows GNU Rust 1.93.1로 공식 준비 엔진 14adbbf83c779371과 해당 255개 패치의 SHA를 확인했다. 동일 고정 입력의 오프라인 엔진 캐시로 현재 래퍼·라이브러리·앱 테스트 바이너리를 빌드했다.

    build/nr22-n034-search-identity/n034.exe reference_selection_dialog:: --test-threads=1 --nocapture

14건 통과, Poppler 혼합 검사 1건 제외. 로그 build/nr22-n034-search-identity/test.log · SHA-256 C299C8FF1E744115F1CACB88434EBFA2A97251B6FD583B31B6989B7D51C0526F.
