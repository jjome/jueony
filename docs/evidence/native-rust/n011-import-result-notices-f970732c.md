# NR-11 N011 스타일 가져오기 결과 구분

기준 `f970732cf`. 문단·글자 스타일 목록은 동일한 엔진 스타일 테이블에서 서로 다른 종류를 필터링하므로 같은 숫자 ID가 두 목록에 동시에 나타나지 않는다. 테스트의 마지막 행 선택은 사본 이름이나 종류를 보장하지 않는다. 정확한 이름·ID와 실제 게시 바이트를 대조하는 54차 후보 `7a7e103c0`의 결과를 기다린다.

가져오기 메뉴는 승인 직후 원본 지문과 대상 탭·문서·업무 범위를 검사한다. 래퍼는 문단·글자 모양, 고유한 다음 스타일 이름과 실제 정의, 글꼴 종류·일곱 슬롯, 탭과 테두리, 대상 DocInfo 재생성 가능성을 검사한다. 지원 범위를 바꾸지 않았다. 예전 화면은 보호된 대상과 엔진 실패까지 리소스 불일치로 안내했다. 후속은 보호·오래된 대상·내용 손실을 각각 표시한다. `Unsupported`에서는 리소스와 다음 스타일 확인 범위를 함께 안내한다. 이 오류에는 래퍼의 여러 지원 제한이 합쳐져 있어 특정 레코드가 다르다고 단정하지 않는다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_style::tests::native_style_export_save_dialog_and_import_roundtrip -- --exact --nocapture --test-threads=1
```

이번 분기에서는 소스 대조와 Git diff 검사만 수행했다. 정확한 출처 선택과 런타임 원인은 54차 HWND 결과로 구분한다.
