# NR-12 N008 HWP 평면 표 내부 행 나누기

기준 `e94ea9a93`. 기존 A048 경로에서 HWP를 일괄 거절했다. A049 HWP 붙이기는 반대로 쓰기 전후의 모델을 엄밀히 확인하고 HWP에 다시 저장·재열어 자원과 쪽 구조를 확인한다.

HWP 2×2 합성 표에 동일 검사를 그대로 적용한 최초 후보는 `EditFailed`였다. 새 구분 문단의 임시 줄 배열 한 건이 재열기에서 비었고, 새 두 문단 헤더는 10→12바이트, 합성 표의 기존 짧은 제어 헤더는 38→42바이트로 기록됐다. 두 표의 주소, 네 셀의 모델, 자원 지문과 1쪽 수는 유지됐다. 전체 공개 쪽 투영도 일치했고 표 경계는 앞 표 `(117.16, 136.04, 559.3867, 17.0933)`, 뒤 표 `(117.16, 178.24, 559.3867, 17.0933)` DIP였다.

래퍼는 원래 HWP 파일이 모델로 정확히 재구성되는 시료에만 기존 나누기를 허용한다. 새 임시 구분 줄과 정확히 확인한 짧은 헤더 보완만 재열기 비교용 모델에 반영한다. 실제 편집 모델과 파일 바이트에는 보정을 쓰지 않는다. 저장 손실 0, 두 표 레코드, 나머지 전체 섹션 모델, 글자·셀·표의 쪽 투영 및 문서 자원이 일치할 때만 편집을 확정한다. 실패 시 기존 원자 편집으로 원복한다. 기존 캡션·병합·쪽 경계 보호와 A048 Agent의 HWP 차단은 유지한다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib table_rows::tests -- --test-threads=1 --nocapture
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests native_a048_menu_confirms_cancels_and_reopens -- --test-threads=1 --nocapture
```

## 실행 결과

윈도우 GNU Rust 1.93.1과 고정 엔진 2d33cc40da36477e를 사용했다. 래퍼 10/10 및 격리 HWND 수동 메뉴 1781과 A048 기존 Agent 보호 2/2 통과. 수동 HWP·HWPX에서 행 0 거절, 낡은 셀 선택, 승인 취소, 새 두 표의 저장·재열기, 한 번 Undo와 두 번째 Undo의 무변경, 원본 바이트 및 병합 시료 차단을 확인했다. A049는 기존 래퍼의 HWP 붙이기와 보호 경계를 확인했다. A049 HWND, 한컴 한글, 실제 모델은 미실행이다.
- layout-probe 로그 build/nr12-n008-hwp/layout-probe.log · SHA-256 17b20b92e34d1ae73b75de6a75723eeb8aa5b5ece410e03b9f518260e68890af
- wrapper-final 로그 build/nr12-n008-hwp/wrapper-final.log · SHA-256 643601be11d314048a0fccb7591613e5745a1e8fc9efb60093b6c3efc9991271
- manual 로그 build/nr12-n008-hwp/manual.log · SHA-256 5c2931ac7be37c7d09152d650717d7c3977da26bdef195c5974806167c89dac3
- a048 로그 build/nr12-n008-hwp/a048.log · SHA-256 0ea8ba99c9e15b502fe34be80841d0d97862cfceb953d605035b4046d59582ed
