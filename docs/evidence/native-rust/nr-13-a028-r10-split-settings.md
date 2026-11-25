# NR-13 A028 Win32의 로컬 새 구역 설정

기준 `7f346166626dbf66cbada8df5a4733c74706249b`. 기존 명령 1666에서 대상 캐럿을 확인하고 새 구역의 설정 상속 또는 로컬 설정 입력을 선택한다. 직접 입력은 기존 용지 설정 창과 한 줄 입력 창을 사용한다. 후자에서 빈칸을 승인하면 쪽 테두리 설정을 상속하고, 0–3을 선택하면 공통·홀수·짝수에 적용할 머리말·꼬리말 포함 값을 고정한다. 선택 창·용지 창·테두리 창의 취소는 네트워크 요청 전에 종료한다.

R10 `split_body_section`은 기존 고정 프롬프트와 엄격한 `{"slot":0}` 계약을 유지한다. 새 구역 설정과 원문은 로컬에만 남는다. 모델이 임의 설정을 추가한 응답은 기본·직접 입력 방식 모두 거절된다. 직접 입력한 값은 별도 편집 승인 전 같은 형식의 사본에 적용해 재열기 검사를 하고, 승인 화면의 변경 내용 맨 위에 표시한다. 실제 적용에는 화면과 같은 승인 객체를 사용하고 탭·리비전·쪽·캐럿·잠금 검사를 다시 수행한다.

## 재현

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a028_section_break -- --test-threads=1 --nocapture
```

격리 HWND 표적은 합성 HWP/HWPX를 사용한다. 슬롯 단독 응답과 로컬 설정, 대상·설정 방식·네트워크·편집 취소, 원격 필드 주입, 승인 후 캐럿·탭·잠금 변경, 동형식 재열기·이웃 용지·단일 Undo와 원본 바이트를 검사한다. 한컴 한글과 외부 실계정은 실행 범위 밖이다.

## Windows 실행 결과

기존 Windows GNU Rust 1.93.1, 준비 엔진 2d33cc40da36477e 및 고정 오프라인 캐시를 재사용했다. 무시 경로에 소스를 복제하고 A028 외 Rust 시험 등록만 제외해 코드 생성을 줄였다. 제품 코드와 재사용 하니스는 그대로 컴파일했다. 최종 링크 종료 0, 실제 격리 HWND/loopback 종료 0. HWP·HWPX에 각각 12개 시나리오가 통과했다. 첫 실행에서 두 성공 사례가 같은 출력 이름을 사용해 저장이 중단됐고, 출력 이름을 분리한 최종 실행에서 양쪽 재열기를 확인했다.

원시 로그: build/nr13-a028-r10/local-settings-hwnd-final.log
SHA-256: daf2021852cf0d147435b95d0c511e0012138d0f2bad79be5c7d98298e0c1564
링크 로그: build/nr13-a028-r10/local-settings-link-final.log
