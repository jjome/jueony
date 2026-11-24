# NR-13 · G063 같은 문서의 PNG 본문 쪽 붙이기

기준 `1dc5f9e9`. 원본 쪽 식별을 재사용하는 읽기 승인과 한 번의 쪽 붙이기 포트를 추가했다. 동일 앱 인스턴스의 동일 리비전과 최종 일반 문단 끝의 캐럿만 받는다. 원본과 대상은 기본 문단·글자 모양을 사용해야 한다. 기존 원본 모델 검사는 여러 단, 복수 개체, 표, Caption과 복합 구조를 거절한다.

래퍼가 한 체크포인트에서 실제 쪽 나누기, 원본 텍스트, 새 직접 PNG 삽입을 적용한다. 기존 쪽의 전체 조판과 새 쪽의 원본 조판, 물리 쪽 수, 앵커와 새 내장 자원 위치를 대조한다. 실패하면 체크포인트를 복원한다. 앱 이력에는 성공 한 건을 기록한다. 같은 PNG를 새 내장 자원으로 저장하므로 파일에 중복 바이트가 생길 수 있다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

공식 Windows 준비 엔진 `14adbbf83c779371`의 255패치 이름과 SHA-256을 대조한다. 직접 검증은 현재 앱·래퍼를 Windows GNU Rust 1.93.1로 빌드해 공식 준비 캐시를 링크한다. 출력 및 폐기용 프로필 위치는 `build/g063-append`다. Win32 메뉴, 외부 한글 및 사용자 자료는 범위 밖이다.

공식 255패치 Windows 캐시로 빌드한 direct/copy-tests.exe --test-threads=1 --nocapture에서 4건 통과(4.23초). HWP·HWPX 저장 재열기, 3→4쪽과 기존 쪽 조판, 원본과 새 그림의 바이트·크기, 새 앵커, 단일 Undo 바이트 복원, 잘못된 위치와 다른 앱 승인 거절, 표가 있는 대상의 무변경 거절을 확인했다. 실행 로그는 build/g063-append/direct/test.log다. 교차 페이지 표와 Caption의 독립 합성 사례 및 중간 실패 강제 주입은 이번에 실행하지 않았다. 별도 Cargo 전체 의존성 빌드는 직접 검증 통과 후 종료했다.
