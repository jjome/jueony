# NR-21 N031 · 승인 단일 편집의 확정 전후 취소 기록

기준 `b6fc20211ed8ececaee71ca6320b36e654f50e53`. 기존 1836의 선택·공급자 전송 동의, R10 로컬 적용 승인, 적용 메시지와 원자적 문서 편집을 재사용한다.

확정된 1836의 단일 제안에서만 승인된 원본 구간과 변경 전 문구를 가져온다. 적용이 실제 변경으로 성공하고 그 위치의 결과를 현재 문서에서 다시 읽어 승인된 제안과 대조한 뒤 창의 마지막 영수증을 갱신한다. 영수증은 검토 번호, 전후 문서 리비전, 구역·문단·원본 UTF-8 구간, 정확한 전후 발췌를 보관한다. 상태 메시지는 주소와 리비전·길이만 표시한다. 새 저장소, 사본, 요청 재시도를 추가하지 않았다.

기존 취소 처리는 대기 승인만 폐기한다. 적용 메시지를 처리하기 전에 정규 AI 취소 확인을 선택하면 문서 확정과 영수증 발행이 일어나지 않는다. 실제 확정 직후에는 정규 HWND 닫기 메시지의 대기 승인 취소 처리를 호출하고 완료/적용 메시지를 재전달해도 이미 발행한 기록이 유지되는지 확인한다. 두 새 시험은 합성 원본을 다시 저장하지 않는다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n030_read_range_edit_requires_separate_transmission_and_application native_openai_rewrite_wire_integration
```

고정 준비 엔진 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 가용 메모리 3,736,223,744바이트에서 시작한 Windows 오프라인 단일 작업 빌드는 2분 21초에 완료했다. 격리 HWND/localhost 표적 2건은 19.98초에 통과했다.

- HWP/HWPX 확정 전 취소에서 권한을 폐기한 뒤 대기 적용 메시지, 완료 신호 및 동일 메뉴를 다시 호출해도 변경·Undo·해당 요청 영수증은 0건이었다.
- 양형식의 확정 직후에는 닫기 요청을 보내고 저장 확인 팝업에서 취소하여 문서를 열어 두었다. 이후 완료/적용 메시지와 메뉴 재호출에 추가 적용은 없었다. 각 문서에 확정된 변경과 영수증이 1건씩 남았으며, 구역 2 문단 1의 원본 UTF-8 `3..7`, `🧩 → 🧪`, 리비전 증가 1을 대조했다. Undo 한 번으로 복원됐고 두 번째 Undo는 없었다. 새 시나리오에서 원본 바이트는 유지됐다.
- 기존 R10 본문 교체 회귀도 통과했다. 영수증은 창 메모리에 보관한다. 실제 프로세스 종료 뒤 영구 보관, 설치 키트 및 실제 공급자는 실행 범위 밖이다.

- `build/nr21-n031-commit-receipt/build.log` SHA-256 `c3d05fe599bc69adb8c204533e6a1f73ecf18a356913501f88eab54e78e964dc`
- `build/nr21-n031-commit-receipt/run.log` SHA-256 `d18c2013bb20994b96e9416a98c0a4f319ea048567777c3333204971e2ceb6ea`
