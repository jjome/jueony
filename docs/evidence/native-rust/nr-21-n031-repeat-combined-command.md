# NR-21 N031 · 대기 중 결합 관찰 재실행

기준은 `1bd49fd62f997b6c4a0a3c724d744eec93e86a2a`다. 기존 `DocumentReadLoop`는 실행당 조회 호출 8회, 중복과 오래된 관찰 거절, 단계 전후 취소를 적용한다. 정규 메뉴 1844의 결합 관찰은 현재 쪽의 표 넘침 1건과 승인받은 선택 본문 1건을 별도 전송 확인 뒤 단일 요청으로 보낸다. 배치와 본문을 묶은 요청에는 도구 선언이 없으며, 결과 표시에도 별도 확인이 필요하다. 기존 양형식 회귀가 선택·쪽 변경, 취소, 결과 확인 중 업무 왕복과 중복 완료 메시지를 다룬다.

신규 사례는 HWP와 HWPX에서 첫 요청을 localhost 서버가 받은 뒤 응답을 보류한 상태로 같은 메뉴 명령을 다시 보낸다. 실제 소유 취소 창에서 아니요를 선택하고, 취소 창 1회, 기존 요청 ID 유지, 취소 미발생, 예비 루프백 포트 미사용 및 새 연결 0건을 검사한다. 첫 응답을 허용한 뒤 완료 메시지를 두 번 보내도 표시 확인과 실제 표시가 각각 1회여야 한다. 배치 스캔과 선택 본문 읽기는 각각 1회, 본문 변경과 Undo는 0회이며 원본 바이트를 보존해야 한다. 제품 변경은 없다.

## 정확 표적

격리 작업트리의 준비 엔진 및 오프라인 캐시로 실행한다.

```powershell
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests -- `
  window::window_model_agent_test::window_g125_model_test::n031_combined_body_and_layout_requires_exact_dual_approval `
  --exact --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. #17과 빌드 순서를 분리하기 위해 신규 Rust 컴파일과 Windows 실행은 보류했다. 외부 모델, 실제 계정과 자격증명, 공용 폴더는 사용하지 않았다.
