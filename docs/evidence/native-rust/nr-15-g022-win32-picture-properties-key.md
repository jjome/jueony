# NR-15 · G022 Win32 그림 속성 키 회귀

기준 `45a86f69`. 기존 P 키 라우팅과 그림 속성·크기 편집 포트를 그대로 사용한다. 새 회귀는 실제 Win32 입력 대화상자의 편집 컨트롤을 읽어 선택한 두 PNG가 각각 6000×3500 및 1500×900 HWPUNIT의 초기값을 여는지 확인한다. 첫 PNG의 대화상자를 승인하기 직전에 둘째 PNG를 선택하면 변경이 거절되고 리비전과 두 크기가 유지돼야 한다.

기존 양형식 경로의 취소, TSF 조합·수정키 보호, 잘못된 크기, 정상 승인, 다른 PNG의 보존, 같은 형식 저장·재열기, 한 Undo 및 원본 파일 바이트 비교를 함께 사용한다. 다른 개체 속성과 표·Caption의 기존 경로에는 제품 변경을 가하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_selected_png_resize_modal_recovers_both_formats -- --test-threads=1 --nocapture
```

위 명령은 재현용이다. Windows GNU Rust 1.93.1에서 공식 엔진 `14adbbf83c779371`의 255패치 SHA-256을 대조하고 동일 기능 플래그의 읽기 전용 오프라인 캐시를 링크했다. 산출물과 합성 프로필은 `build/g022-picture-key`에 둔다. 독립 한글 앱과 전체 Cargo는 실행하지 않았다.

실제 격리 HWND 표적 4건 통과. PNG 크기 속성, 그림 Caption, 표 Caption, 다른 개체와 겹친 쪽의 속성 우선순위를 각각 실행했다. HWP·HWPX에서 표의 P 키가 그림 크기 경로로 가지 않았고 Caption 그림의 리비전은 그대로였다. 로그는 build/g022-picture-key 아래 native_selected_png_resize_modal_recovers_both_formats.log 등 네 파일이다.
