# NR-22 G011 · 로컬 모델과 포트 선택

기준 `6b3b02c64e3855e910b13fa4d8c6b8da7b97c22f`. 기존 모델 모달 틀을 재사용해 세션 전용 `ModelSelection`을 반환한다. 화면에서 주소와 경로는 `127.0.0.1` 및 `/v1/chat/completions`로 고정 표시한다. 사용자는 ASCII 포트 1~65535와 서버의 모델 ID를 입력한다. URL 설정과 API 키 입력란은 없다. 열린 대화상자를 취소하면 호출자는 새 선택을 받지 않는다.

잘못된 긴 포트가 앞의 다섯 자리로 잘려 수락되지 않도록 입력 길이 제한과 값 검증을 구분한다. 공식 공급자의 입력·동의 모달은 기존 계약을 유지한다. 선택 대화상자에서는 네트워크 승인이나 프로필 저장이 일어나지 않는다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- local_model_port_requires_explicit_ascii_nonzero_u16 --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- local_model_hwnd_rejects_bad_port_and_cancel_preserves_selection --ignored --test-threads=1
```

후속 메뉴 ID 후보는 기준에서 확인한 `1819`다. 이 독립 선택 단계에는 공용 메뉴 변경이 없다.

Windows 제품 테스트 타깃을 두 기능 플래그로 빌드한 뒤 각각 한 건을 실행했다. 포트 검증과 실제 격리 HWND에서 긴 입력 거절, 정확한 주소 선택, 수정 후 취소가 모두 통과했다. `build/nr22-g011-local-settings/settings-run.log` SHA-256은 `89995bf4b2137ac1d76d0d80e225cb85b5ca0494457a8eb14942964ffa3c9e6e`다.
