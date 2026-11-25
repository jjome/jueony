# NR-12 N008 / NR-21 A049 HWP 다음 표 붙이기 제안

기준은 `7c73cad285a231ec19d6686f65c0e4b74491fb3d`, 제품 커밋은 `507c41a8f3bab1b1b25790e3ac31d69f44c42ec0`이다. 기존 OpenAI 제안 메뉴 1798과 수동 표 붙이기 경로를 사용한다. 앱에서 현재 편집기·탭·쪽·앞 셀·뒤 표·문서 버전·형식·원본 지문을 캡처한다. 전송 동의 후, 편집 확인을 만들 때, 승인 편집 직전에 다시 확인한다. 첫 승인으로 고정 지시와 단일 슬롯만 전송한다. 두 번째 승인은 동일 형식으로 임시 저장한 사본을 재열어 사전 검증한 경우에만 가능하다.

HWP는 같은 구역·한 쪽의 연속 동폭 1×2 일반 표 두 개에 한한다. 캡션, 복합·병합·보호 셀, 열 너비 불일치, 명시 쪽·단 경계 및 원시 TABLE 재열기 검사는 [기존 HWP 래퍼 계약](nr-12-n008-hwp-join-roundtrip.md)을 그대로 사용한다. HWPX는 기존 호환 범위를 사용한다.

Windows GNU, 준비 엔진 `2d33cc40da36477e`(256패치), 기존 오프라인 캐시와 합성 파일/프로필로 검사했다. 아래 로그와 소형 Rust 하니스 원본은 이 작업트리의 `build/rhwp-wrap/a042-ai`에 있다.

| 검사 | 실제 결과 | 로그 SHA-256 |
| --- | --- | --- |
| `cargo check --release --locked --offline -j 1 --bin jueony-editor-native` | 종료 0 | `293f7815879470736f26f8e36197488170ae935e03a6cd100b07a3d7f1b15153` |
| `cargo check --release --locked --offline -j 1 --features native-isolated-desktop-tests,model-loopback-tests --tests` | 종료 0. 양형식 Win32 메뉴, 별도 승인, 취소, 위조·중복 및 다른 탭·선택·리비전 회귀 컴파일 | `595f7344e3fdd78f38d83512d28617d119a08018a64a1745119878913e871b36` |
| `n008_agent_local.rs` | 종료 0. 두 형식 모두 실제 공유 사전 검증 함수, 전체 쪽 배치의 동일 형식 저장·재열기 대조, 폭 불일치 거절, 외부 원본 교체 감지, 두 표→한 표→Undo 한 번으로 원래 배치 복구, 원본 바이트 일치 | `bbc6f9c63bd7c9959fb921cb0aa948c32a261d8d96bd7e936d824755fa7c8708` |
| `n008_agent_wire.rs` | 종료 0. 실제 WinHTTP localhost에서 승인된 슬롯 0 수용, 좌표 주입 및 중복 거절, 전송 지시와 스키마 확인 | `5b5ae5a827aa214c76642349ff9e749c70a00765f0be070556e549ccaaa160b1` |

로그 파일은 각각 `n008-agent-hwp-bin.log`, `n008-agent-hwp-tests.log`, `n008-agent-hwp-preflight.log`, `n008-agent-hwp-wire.log`다. 재현할 때 저장소 루트에서 `build/rhwp-wrap/a042-ai/env.ps1`을 불러오고 Cargo에 `--manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir "$d/target"`를 추가한다. 하니스는 보존된 소스를 `apps/editor-native/examples`에 복사해 `cargo run --release --locked --offline -j 1 --config profile.release.opt-level=0 --example <파일명>`으로 실행한다. wire에는 `--features native-isolated-desktop-tests`를 추가한다. 사본 입력은 `build/rhwp-wrap/n008-installed-7215e5b4`의 합성 compatible 및 width-mismatch 두 형식이다.

이 후보의 새 Win32 편집기 전체 링크와 메뉴 모달의 종단간 실행은 보류했다. 따라서 GUI의 동의·취소·경합과 두 형식의 승인 후 명령 실행은 회귀 소스와 타입 검사까지다. 실제 공급자, 전체 Cargo, 외부 한컴 문서는 실행 범위에서 제외했다. 이전 정규 설치의 HWP 수동 메뉴 증거는 AI 메뉴 실행 증거로 계산하지 않았다.
