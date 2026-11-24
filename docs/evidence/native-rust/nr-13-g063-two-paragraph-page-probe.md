# NR-13 · G063 두 문단과 직접 PNG 한 개의 합성 검토

기준 `87e666c8`, 고정 엔진 `14adbbf83c779371`의 255개 패치 SHA-256을 확인했다. 원본 가운데 쪽은 연속 일반 본문 두 문단과 첫 문단 끝의 직접 인라인 PNG 한 개로 구성했다. 현재 쪽 승인 포트는 두 형식 모두 원본을 변경하거나 이력을 만드는 일 없이 거절한다.

별도 폐기용 문서에 기존 쪽 나누기, 두 문단 붙여넣기, 같은 PNG·물리 크기 배치 순서를 시험하고 같은 형식으로 인코딩한 뒤 재열었다. HWP와 HWPX 모두 4쪽과 두 문단의 순서, PNG 바이트를 확인했다. HWP에서는 새 쪽 투영이 원본과 일치했다. HWPX에서는 원본 첫 줄 높이 13.33 DIP가 새 쪽에서 32 DIP로 재조판되어 두 번째 문단 시작 Y가 153.60에서 172.27 DIP로 이동했다. 기존 단일 런 높이 예외를 적용해도 두 번째 문단의 위치 변화가 남는다. 따라서 구현 범위는 기존 한 문단으로 유지한다.

기존 판정의 용지·형식·서식·업무 및 탭·표·Caption 경로를 수정하지 않았다. 두 문단을 제품 포트에 연결하거나 해당 시료의 단일 Undo를 검증하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

위 명령은 재현용이다. 실제로는 관련 도메인·래퍼 소스가 동일함을 Git으로 확인하고 전 단계의 255패치 Windows 앱·래퍼를 새 표적에 읽기 전용으로 링크했다. Win32에는 기존 동일 엔진 격리 하니스를 재사용했다. 기준 전체 앱을 새로 컴파일하거나 전체 Cargo를 실행하지 않았다. 출력은 `build/g063-two-paragraph`이며 `two-paragraph-source.hwpx`, `two-paragraph-composed.hwpx`, `test.log`, `existing-win32.log`를 사용한다.

최종 Windows 표적 5건(3.77초)과 이전 동일 엔진 HWND 회귀 재실행 1건(4.89초)이 통과했다. 아래 해시는 폐기용 실패 시료의 SHA-256이다.
 - "two-paragraph-source.hwpx" 84E89E4C06185A3BD1124929CDAC3C8CE58DD937DC7A5D0F107CAF721F959BED
 - "two-paragraph-composed.hwpx" BD175337912E578CBC9C040F8FA82C5F22435D4B77EBD1E3F021605EE15C3ED6
