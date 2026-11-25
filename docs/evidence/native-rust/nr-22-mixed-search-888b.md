# NR-22 / N034 연결 폴더의 HWP·HWPX·XLSX 혼합 검색

기준 `888b4e2b20178d80a9b04635527487f28f5a83fc`. 같은 업무의 한 연결 폴더에서 명시적으로 선택한 HWP·HWPX·XLSX를 최대 64개까지 한 번의 정확 문자열 검색에 포함한다. HWP·HWPX 검색은 기존 작업자에서, XLSX는 기존 Office 조회 경로에서 수행한다. 결과에는 기존 인용 타입과 연결 폴더·원본 ID 검증을 유지한다. 결과에서 한 인용을 선택할 때 해당 형식의 기존 승인 경로가 이어진다. 혼합 창은 파일 갱신을 사용자가 요청하는 방식이며 XLSX의 기존 정확 문자열 검색에 맞춰 질문 순위 버튼을 표시하지 않는다. XLSX 읽기·색인은 기존 Office처럼 창 스레드에서 실행되므로 다량 XLSX의 응답 시간은 별도 검증 범위다.

합성 회귀는 동명 줄기의 실제 세 형식과 고유 파일 ID, HWP 본문·HWPX 표 1행 2열·XLSX `현행!C10` 원문, 새 폴더에 같은 바이트가 있더라도 다시 연결하면 이전 인용 거절, 업무 격리와 원본 보존을 검사한다. 이전 개별 등록 XLSX 시험의 오류 로그는 두 번째 조회기 생성보다 앞선 파일 등록 줄을 가리킨다. 시험 준비에서 프로필과 연결 파일의 부모를 별도 디렉터리로 두고 호출 분기마다 한 조회기만 생성하도록 수정했다.

```powershell
cargo check --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --tests
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_browser_searches_same_stem_native_and_excel_citations -- --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native registered_excel_original_button_displays_cell_and_rejects_replacement_or_detach -- --test-threads=1
```

Windows GNU Rust 1.93.1에서 첫 번째 명령을 실행해 종료 코드 0을 확인했다. 준비 엔진은 256패치, 소스 ID `2d33cc40da36477e`, 준비 매니페스트 SHA-256 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다. 타입 검사 로그는 `build/nr22-mixed-888b/cargo-check.log`, SHA-256 `6457be4e9478f239a4bc3f6783a9b627cfc90e6242791dd594b843b4faccc499`다.

별도 테스트 매니페스트로 제품 라이브러리와 clipboard, reference_approval, reference_selection_dialog 모듈을 링크했다. 전체 편집기는 링크하지 않았다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-mixed-888b/Cargo.toml --target x86_64-pc-windows-gnu --test nr22_mixed -- --test-threads=1
```

첫 Windows 실행에서 혼합 검색은 통과했다. 수정한 개별 등록 시험은 파일 등록과 첫 원본 확인을 지나, 원본 교체 거절 후 파일을 복원하고 다시 선택할 때 버튼이 꺼진 채로 남는 결함을 발견했다. 원본 확인이 실패하면 이전 바인딩을 폐기하도록 수정했다. 다시 선택할 때는 기존 미리보기와 원본 검증을 다시 통과해야 한다.

최종 Windows 타입 검사 종료 코드 0. 하니스 37건 통과, 0건 실패, 1건 제외. 혼합 검색과 개별 등록 XLSX의 교체·연결 해제 회귀를 모두 포함한다. 제외된 시험은 신뢰된 로컬 PDF 추출기가 필요하다. 설치 패키지와 대량 XLSX 응답 시간은 미검증이다. 공급자 요청은 없었다.

- `build/nr22-mixed-888b/cargo-check-final.log` SHA-256 `9e4094ad40922028c338357941dd79cc2574982dc1abb4ff7f9462d8efdf2c44`
- `build/nr22-mixed-888b/cargo-test.log` SHA-256 `c562f6cea77f482e4ac964788f1a54dca0d9488ce6f7e17199adb4daf0421f9d`
- `build/nr22-mixed-888b/cargo-test-first.log` SHA-256 `dcbc509926bedebecff386f255e2cdc424adec3636e694dbf4ae8a907c1aead0`
