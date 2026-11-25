# NR-12 N008·A048 HWP Agent 표 행 경계 나누기

기준 `97cffc8b3`. 기존 메뉴 1692와 고정 `split_table` 슬롯 0 계약을 유지했다. 활성 탭과 업무 저장소 리비전, 실제 표·행·셀 선택, 표시 쪽, 파일 형식·리비전과 원본 지문을 로컬 승인에 묶었다. 로컬 경계 확인, 전송 동의 및 별도 편집 승인을 사용한다. 기존 공통 적용 큐에서 TSF 상태와 편집 잠금을 확인한다.

HWP와 HWPX에서 선택한 형식 그대로 사본을 나누고 저장·재열어 두 표의 주소를 확인한다. 실제 편집도 동일한 래퍼 포트를 쓰며 HWP에는 N008의 모델·자원·조판 재열기 가드를 적용한다. 한 쪽의 단순 비병합 2×2 표에서 둘째 행 위의 경계만 허용한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a048_table_row_split -- --test-threads=1 --nocapture
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a049_join_release_menu -- --test-threads=1 --nocapture
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib a048_split_refuses_caption_spans_and_page_boundary -- --test-threads=1 --nocapture
```

## 검증 범위

Windows GNU Rust 1.93.1, 고정 준비 엔진 `2d33cc40da36477e`, 격리 HWND와 합성 WinHTTP loopback을 사용했다. HWP/HWPX 각각 14개 A048 시나리오가 통과했다. 초기 경계 확인·전송 동의·편집 승인 취소, 모델의 행 좌표 주입, 첫 행·병합·여러 쪽, 승인 후 셀·탭·업무·원본 변경, 편집 잠금, TSF 상태를 읽을 수 없는 상황, 정상 적용을 확인했다. TSF 사례는 적용 큐에서 테스트가 임시 접근 충돌을 만들어 공통 방어를 확인했다.

정상 HWP/HWPX 사본의 두 표 주소·1×2 격자·네 셀 치수와 텍스트·후속 문단, 원본 바이트 및 한 번 Undo를 확인했다. 캡션·병합·쪽 경계 거절의 래퍼 표적은 동일한 `table_rows.rs`와 동일한 엔진으로 빌드된 N008 수동 검증 러너에서 재실행했다. 한컴 한글, 실제 외부 공급자나 사용자 파일은 사용하지 않았다.

A049 실제 메뉴의 HWP/HWPX 인접 호환 표 붙이기도 통과했다. A049 변경은 폐기 프로필을 명시한 시험 코드 한 곳이다. 두 HWND 표적과 래퍼 보호 표적은 각각 종료 0이었다.
- a048 로그 build/nr12-n008-agent-hwp/a048.log · SHA-256 40117c5dc4227ca87c00b68bdc4af6042dfc461a04f7aa3290a35bc804e3cad9
- a049 로그 build/nr12-n008-agent-hwp/a049.log · SHA-256 dae41c660df60a34bb811cc204816f16ac335696c3739dde0e904d63b95100bd
- wrapper-protection 로그 build/nr12-n008-agent-hwp/wrapper-protection.log · SHA-256 9781c40c2fbdcc38a2036bfefe4b5b2e5cc34e95c32308fe33ca225eaaf6d354
