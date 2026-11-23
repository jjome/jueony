# NR-15 / B074 한 자리 제곱근의 Win32 잉크

기존 [숫자 분수 경로](nr-15-win32-numeric-fraction-ink.md)에 검정 한 자리 제곱근 `sqrt {3}` 형태를 추가했다. 엔진이 조판한 다섯 점의 꺾은선과 단일 숫자 텍스트를 읽는다. Direct2D는 제곱근 기호의 획과 윗선을, DirectWrite는 숫자 글리프를 그린다. 기존 수식 경계 안에서만 그린다.

지원 범위는 본문 직속이며 온전히 보이는 검정 단일 숫자 제곱근이다. 근지수가 있는 수식, 복합 피제곱근, 색상·글꼴 변형 등은 기존 수식 경계와 정보 조회를 사용한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_single_digit_radical_ink_matches_in_hwp_and_hwpx_hwnds -- --test-threads=1 --nocapture
git diff --check
```

두 형식에서 실제 Win32 HWND의 비선택 상태 픽셀을 읽어 기호의 사선과 윗선, 피제곱근 숫자의 잉크를 구분한다. 경계와 잉크 픽셀 마스크를 비교하고, 실제 클릭으로 같은 수식 소유자를 선택해 경계 강조의 픽셀이 변하는지 검사한다. 읽기·선택 뒤 문서 버전, 저장 직렬화 바이트와 입력 파일이 유지되는지도 확인한다.

[검증된 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 현재 소스를 `rustc --test`로 링크했다. 비활성 데스크톱의 양형식 제곱근 테스트가 통과했다. 두 형식의 경계는 X 113.3867, Y 154.1867, 너비 23.3333, 높이 22.4 DIP였고 잉크 마스크가 일치했다. 기존 숫자 분수 잉크와 읽기 전용 수식 정보 회귀도 각각 통과했다. 한글 앱 자체의 렌더 결과 비교는 남아 있다.
