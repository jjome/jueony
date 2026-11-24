# NR-21 N004 OpenAI 병합 주 셀 합성 검증

기준 `7f39da54cd6d837d7ea7c786a421ba7a8aa0bf0a`. 시험 빌드의 `generate_replace_primary_loopback`은 로컬 WinHTTP에서만 `replace_primary_cell_range`를 등록한다. 완료된 단일 호출에서 정수 슬롯 0과 최대 4000자의 교체 문자열을 받는다. 추가 인수, 제어 문자 및 개체 대체 문자를 거절한다. 편집기·문서·셀·문단·바이트 범위는 기존 내부 승인 포트가 로컬에서 캡처하고, 요청에는 정해진 지시만 보낸다.

Win32 하니스는 기존 요청·전송 검토와 N045 검사 후 합성 응답을 받고, 현재 대상과 일치하면 별도 편집 검토로 넘긴다. 동일 형식 임시 사본의 저장·재열기 후 적용하는 기존 N004 경로를 사용한다. 일반 메뉴와 공식 제공자 경로는 이 후보의 범위 밖이다.

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 캐시 기반 `rustc --test` 바이너리 `build/rhwp-wrap/n045-app/n004-wire-tests.exe`를 사용한다. 같은 필터의 Cargo 재현 명령은 다음과 같다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/n004-wire-target'
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_openai_replace_primary_loopback -- --ignored --nocapture
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_agent_replace_primary_roundtrip -- --nocapture
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_agent_split_primary_approval_preserves_both_formats -- --nocapture
```

HWP·HWPX에서 각각 11개 요청 사례와 중첩 셀 캡처 거절이 통과했다. 전송·정책 거절, 잘못된 JSON 인수, 셀 주소 주입, 중복, 제어 문자, 길이 초과, 통신·검토 취소, 수동 분할 뒤 오래된 응답은 적용하지 않았다. 정상 승인에서는 변경 사본과 한 번 Undo한 사본을 각각 저장·재열었다. 대상의 나머지 문구와 이웃 셀, 원본 파일 바이트가 보존됐다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `n004-wire.log` | `8232286ccb264748f65bf6de9647127f0923509cc1be7cf206806163f1ec8f38` |
| `n004-wire-internal.log` | `73c312e5aeba1b173425ca3c6d129164211ade57113390b8e40747890bfb5073` |
| `n004-wire-split.log` | `e65be1ad90770b87d822997af43fea8809738862c8820daecf4fdf6ca7ae7a6f` |
