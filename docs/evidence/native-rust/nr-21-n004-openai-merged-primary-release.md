# NR-21 N004 OpenAI 병합 셀 문구 교체 출시 경로

기준 `57d8006c`. **AI → OpenAI 가로 병합 셀 문구 교체 제안…**(1615)을 N003 분할과 별도로 등록한다. 사용자는 현재의 최상위 가로 병합 주 셀에서 문단 번호와 해당 문단에 한 번만 나오는 문구를 로컬 대화상자에 지정한다. 범위는 입력 후 기존 편집기·리비전·셀과 대조해 UTF-8 바이트로 고정한다. 중복 문자열은 어느 위치인지 확정할 수 없으므로 거절한다.

요청 창에서 사용자가 입력한 교체 지시만 전송 검토에 들어간다. 로컬 범위 입력, 원문과 좌표는 자동으로 전송되지 않는다. 기존 OpenAI `gpt-4.1-mini` 설정, N045, 고정 목적지, 요청 취소를 재사용한다. 단일 슬롯 0과 교체 문자열만 디코딩하고 기존 N004 검토에 넘긴다. 독립 편집 승인 뒤 같은 형식의 사본 저장·재열기 검사에 통과해야 적용한다.

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 격리 프로필과 합성 키를 사용한다. 실제 OpenAI 서비스·운영 키·외부 HTTP는 범위 밖이다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/n004-release-target'
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_openai_replace_primary_release_menu -- --ignored --nocapture
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' win32_menu_ids_match_only_genuine_menu_commands
cargo build --offline --locked --release -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu
```

격리 Win32에서 각 형식의 정책 거절, 편집 취소, 정상 적용과 한 번 Undo가 통과했다. 루프백에서 입력한 지시만 전송되는 것을 확인했다. N003·N004 내부 승인 및 메뉴 ID 회귀가 통과했다. 캐시 기반 `rustc` 최적화 일반 링크로 생성한 `n004-release-editor.exe`에서 두 메뉴 레이블을 각각 확인했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `n004-release.log` | `3f6f0474db1851150a918951207a437aade89eb59e761db8bcac543a0c368acb` |
| `n004-release-ids.log` | `119709bcd54645fe3192f8eff9b9d886d3732803fd6d4fc1d2278fe8ec2712cd` |
| `n004-wire-internal.log` | `c698ee82ad8275b964223e272c1a09e3219095a589935a1bb768f4643ecdb0a1` |
| `n004-wire-split.log` | `e3ba24a38513fd697c0d1ab9d45201b45570df74dc0641e09134a539649f934c` |
| `n004-registration.log` | `05eecdd09589d119a8c5c5f2b55fe7ee19dc69d1b237a4df1cab6050b8c3e248` |
| `n004-ordinary-build.log` | `050d2269d7c75e9f5788af2f7d5beafa9335217e4c1c5cb199936a8af1991934` |
