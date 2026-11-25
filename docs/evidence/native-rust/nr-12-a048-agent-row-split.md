# NR-12 A048 Agent 표 내부 행 경계 나누기

기준 `ca6e4e49`. Win32 모델 메뉴 1692에서 사용자는 현재 표의 둘째 행 셀을 선택하고 그 위 경계를 로컬에서 확인한다. 기존 수동 편집 포트의 보호 범위를 그대로 사용한다. HWPX의 한 쪽 단순 2×2 표만 후보로 삼으며, HWP·복합 표와 바깥 경계는 거절한다. 일반 표 나누기 메뉴 1781은 기존 경로를 사용한다.

전송 전에 같은 형식 사본을 나누고 재열어 앞뒤 표 주소를 확인한다. 기존 공급자 동의 다음에는 고정 프롬프트와 `split_table`의 슬롯 0만 전송한다. 셀 좌표, 원문과 파일 내용은 로컬에 남는다. 편집 승인에는 쪽·구역·본문 앵커·행 경계와 나눈 뒤의 격자를 표시한다. 적용 시 탭·표·셀 선택·쪽·리비전·파일 원본·편집 잠금을 다시 확인하고 기존 나누기 포트에서 단일 Undo를 만든다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a048_table_row_split -- --test-threads=1 --nocapture
```

합성 자료만 사용한다. 정규 설치본, 외부 실계정 및 한컴 한글은 범위 밖이다.

## 실행 결과

Windows GNU Rust 1.93.1과 기존 256패치 준비 엔진 2d33cc40da36477e를 재사용했다. 무시 경로의 소스 사본에서 A048 외 시험 등록만 제외했다. 첫 링크는 2GiB 가드 종료 125였다. 재시도와 격리 HWND/WinHTTP loopback은 종료 0이었다. HWP 무변경과 HWPX 10개 시나리오를 확인했다. HWPX 성공 사본에서 서로 다른 앞뒤 표 주소, 1×2 격자, 네 셀의 치수와 본문, 후속 본문, 원본 바이트 및 단일 Undo를 대조했다.

원시 로그는 build/nr12-a048-agent/hwnd.log 이며 SHA-256은 2682a28064aac2d277dd8a1736a568fdcd6401563d4fac2aeb810c72e77ecdb6 이다. 링크 기록은 build/nr12-a048-agent/link-retry.log 이다.
