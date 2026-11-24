# NR-22 N034 · 연결 XLSX의 읽기 전용 원본 확인

기준은 1dc5f9e9a94a5f711903e6c38e694cfb621e4869다. 연결 XLSX 행을 고를 때 기존 셀 인용을 검증하고 파일 ID·SHA-256·업무 리비전을 묶는다. 원본 확인은 파일 ID와 지문을 다시 검사하고, 동일한 바이트에서 이미 판독한 전체 셀 값과 시트명·A1 주소를 읽기 전용으로 표시한다.

수식과 캐시 값은 기존 정책대로 검색·인용에서 제외한다. 외부 연결 및 VBA·매크로 시트의 표준 패키지 표식을 발견하면 원본 확인에 이유를 표시한다. XLSX 데이터는 외부로 실행·전송하지 않는다.

실제 Win32 컨트롤에서 중복 문자열이 있는 후보 중 현행!C10을 골라 전체 셀 값과 위치를 확인했다. 동일 바이트의 별도 파일로 경로를 바꾸면 이전 바인딩을 거절했다. 별도 합성 시험에서 변경된 바이트, 날짜·금액·단위의 중복 위치, 불활성 매크로/외부 링크 표식, 저장된 수식 캐시 제외를 확인했다. HWP/HWPX 원본 확인도 함께 실행했다.

공식 준비 엔진 14adbbf83c779371의 매니페스트 SHA-256 및 패치 255개의 SHA-256을 대조했다. 정식 준비 소스로 빌드한 기존 오프라인 엔진 캐시를 사용해 현재 래퍼·앱 라이브러리 및 앱 테스트 바이너리를 Windows GNU Rust 1.93.1로 빌드했다.

    build/nr22-n034-excel-original/n034.exe reference_selection_dialog:: --test-threads=1 --nocapture

14건 통과, Poppler 혼합 검사 1건 제외. 로그 build/nr22-n034-excel-original/test.log · SHA-256 C7B074F2D9AF008245F0824F68B6010B93FD128FF6556DDB65E52F5CCE7EE910.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native reference_selection_dialog:: -- --test-threads=1 --nocapture

파일 ID는 행을 선택할 때 묶는다. 첫 선택 전 동일 바이트로 바뀐 별도 파일의 ID 비교, 실제 Excel 렌더링과 수식 계산, 실제 계정 및 물리 입력은 미검증이다.
