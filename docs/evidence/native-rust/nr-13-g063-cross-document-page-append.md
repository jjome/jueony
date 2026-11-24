# NR-13 · G063 같은 형식의 두 열린 문서 사이 PNG 본문 쪽 붙이기

기준 `e1a59164`. `preview_png_body_page_transfer`와 `append_png_body_page_transfer`가 동일 앱 인스턴스의 서로 다른 원본·대상 문서 ID와 두 리비전, 원본 쪽·개체 주소, 대상 마지막 문단 끝 캐럿을 승인에 묶는다. 적용 전 원본의 읽기 증거를 다시 계산하고 대상 리비전과 편집 조건을 다시 검사한다.

원본은 기존 단일 PNG 본문 쪽 범위에 한정한다. 대상은 기존 한 단·단일 구역 본문 검사에서 검증된 3~32쪽으로 제한한다. 대상에 이미 PNG가 있다면 기존 한 쪽 PNG 검사를 다시 통과해야 한다. 실제 열린 HWP5 두 문서 또는 HWPX 두 문서만 가능하며, 용지와 기본 서식 선언 및 글꼴 지문이 일치해야 한다. 비교가 불가능하거나 숫자 참조의 의미가 일치하지 않으면 거절한다.

기존 원자 삽입이 대상의 새 쪽, 텍스트와 PNG를 한 체크포인트에서 만든다. 원본 자원 번호는 소스 식별에만 쓰고 PNG 삽입으로 대상의 새 번호를 얻는다. 대상 기존 쪽, 새 쪽 투영, 앵커, 자원 위치를 검사하며 실패 시 대상 전체를 복원한다. 기존 동일 문서와 Win32 메뉴는 유지한다. 다른 형식과 새 메뉴는 범위 밖이다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

위 Cargo 명령은 재현용이다. 실제 Windows 표적은 GNU Rust 1.93.1, 검증된 엔진 `14adbbf83c779371`와 255개 패치 SHA-256, 기존 읽기 전용 오프라인 의존성으로 직접 빌드한다. 폐기용 프로필과 로그는 `build/g063-cross-doc`에 둔다. 일반 릴리스나 전체 Cargo는 시작하지 않았다.

Windows copy-tests-final.exe --test-threads=1 --nocapture 4건 통과(4.50초). HWP→HWP와 HWPX→HWPX 재열기에서 기존 대상 PNG와 조판, 새 PNG 바이트·크기·앵커·본문, 원본 인코딩과 두 입력 파일 바이트, 대상 한 Undo를 확인했다. 대상의 새 자원 위치는 삽입 트랜잭션에서 확인했다. 양쪽 stale, 다른 앱 인스턴스, 다른 형식과 용지의 거절을 검사했다. 로그는 build/g063-cross-doc/final-test.log다. Win32와 외부 한글은 미실행이다.
