# NR-13 · G060 확인된 본문 쪽 텍스트 복사

기준 `a8ac6885`. 앱 포트 `preview_body_page_text_copy(source, page, destination, at)`는 고정 엔진에서 기존 G059가 사용하는 읽기 전용 쪽 소유권 검사를 재사용한다. 최대 32쪽의 단일 구역·가로쓰기·한 단의 원본에서 쪽마다 명시적으로 분리된 일반 본문 문단 하나가 확인된 경우, 내부 쪽의 텍스트를 읽는다. 대상은 같은 앱 인스턴스에서 확인된 일반 본문 문단의 유효한 UTF-8 경계다. 원본 문단에 바로 재삽입하는 요청은 거절한다. 같은 문서의 다른 문단과 별도 문서의 문단을 지원한다.

승인 객체는 앱 인스턴스, 원본 리비전·쪽, 대상 리비전·캐럿을 함께 고정한다. `paste_body_page_text`는 원본을 다시 검증하고 대상의 기존 버전 지정 본문 삽입을 한 번 호출한다. 삽입 결과는 한 Undo로 복원할 수 있다. 대상의 글자·문단 서식과 용지 설정을 사용한다.

이번 범위는 일반 본문 텍스트 삽입이다. 빈 문자열 쪽, 첫·끝 쪽, 여러 문단, 표·그림·앵커·배경을 품은 원본, 소스 서식·용지·쪽 나누기 복제, 메뉴 및 시스템 클립보드 연결은 후속 범위다. Workspace와 Agent 경로에 연결하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy --test native_body_page_removal
```

준비 엔진 `51a97fdb577378f1`에서 패치 이름·개수·SHA-256을 대조했다. Windows GNU Rust 1.93.1 및 llvm-mingw에서 읽기 전용 캐시 의존성으로 앱과 테스트를 직접 컴파일한다. 위 Cargo 명령은 재현용이다. 격리 출력·임시 프로필 및 로그는 `build/g060`에 둔다.

최종 Windows 바이너리에서 `native_body_page_text_copy.exe --nocapture`와 `native_body_page_removal.exe --nocapture`가 각각 1건 통과했다. 복사 회귀 안에서 HWP·HWPX 저장·재열기, 원본 바이트, 기존 쪽 수와 대상 용지, 같은 문서의 원본 문단, 단일 Undo, 오래된 양쪽 리비전과 다른 앱 인스턴스의 무변경 거절을 검증했다. Win32 메뉴, 전체 Cargo 빌드와 외부 앱은 실행하지 않았다.
