# NR-15 / B074 Win32 숫자 분수 잉크

기존 [수식 정보 후보](nr-15-win32-equation-inspector.md)는 엔진의 조판 경계와 선택 강조 픽셀을 검증했다. 이번 후보는 검정 숫자 분수 `1 over 2`처럼 엔진이 두 개의 숫자 텍스트 요소와 한 개의 가로선을 내보내는 경로에 수식 잉크를 추가한다.

완전히 보이는 본문 직속 수식에 대해 엔진이 생성한 SVG 조각을 투영한다. Win32 렌더러는 좁은 형식의 세 요소만 받아들인다. 분자와 분모는 엔진 기준선 좌표에서 DirectWrite의 Times New Roman으로 그리며, 분수선은 엔진 좌표와 두께로 Direct2D에 그린다. 조판 경계 밖은 잘라낸다. 제곱근, 색상·기울임, 복합 분수, 클리핑된 수식 등은 기존 경계·정보 조회 범위를 따른다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_numeric_fraction_ink_matches_in_hwp_and_hwpx_hwnds -- --test-threads=1 --nocapture
git diff --check
```

동일한 엔진 생성 문서를 HWP와 HWPX로 다시 열어 각 실제 HWND의 조판 경계 내부를 읽는다. 선택은 하지 않는다. 엔진이 지정한 분수선의 행 위·근처·아래에서 각각 분자, 분수선, 분모의 픽셀을 확인한다. 두 형식의 경계와 잉크 픽셀 마스크를 비교하고 입력 파일의 원본 바이트를 확인한다.

[검증된 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 현재 소스를 `rustc --test`로 링크했다. 격리 Win32 데스크톱에서 분수 잉크와 기존 읽기 전용 수식 정보 회귀가 각각 1건 통과했다. 두 형식의 조판 경계는 X 156.3467, Y 143.5467, 너비 17.7333, 높이 45.5467 DIP였고 비교한 영역의 잉크 마스크가 정확히 일치했다. 한글 앱 자체의 렌더와 비교하는 시험은 남아 있다.
