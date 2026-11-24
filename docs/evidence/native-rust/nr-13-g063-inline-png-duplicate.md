# NR-13 · G063 직접 인라인 PNG 복제

기준 `60d80fcd`. 공개 앱 포트 `duplicate_inline_png(version, page, source, at)`는 한 버전의 같은 문서에서만 주소를 해석한다. 지정한 물리 쪽에 직접 그림 한 개가 있고 주소가 일치해야 한다. 추가 그림, 표, 수식, 글상자, 기본 사각형이 있는 소스 쪽은 거절한다. 기존 인라인 PNG 읽기 검사로 Caption, 잠금, 복합 원본 문단과 후행 앵커가 아닌 경우를 거절한다. 기존 삽입이 다른 일반 본문 문단의 앵커, PNG 바이트, 물리 크기, 조판 적합성을 검증하며 이력 한 건을 기록한다.

삽입은 새 내장 자원 ID를 할당한다. 원본과 같은 PNG 바이트가 별도 자원으로 저장되므로 파일이 커질 수 있다. 원래 그림과 자원은 유지한다. 이 포트는 그림 개체 한 개만 복제한다. 쪽 전체와 본문을 함께 복제하는 동작, 탭·문서 간 전달, Caption이나 복합 그림, 메뉴와 클립보드는 범위 밖이다. 기존 순수·굵기 텍스트 메뉴는 유지한다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

Windows GNU Rust 1.93.1과 llvm-mingw에서 준비 엔진 `51a97fdb577378f1` 및 읽기 전용 오프라인 캐시로 현재 래퍼·앱·테스트를 직접 컴파일한다. 출력과 합성 프로필은 `build/g063-duplicate`에 둔다.

Windows copy-tests.exe --test-threads=1 --nocapture 4건 통과(15.81초). HWP·HWPX 실제 파일에서 원본 그림과 복제 PNG의 바이트·크기, 새 앵커 0, 세 쪽 유지와 단일 Undo 바이트 복원을 확인했다. 잘못된 쪽과 기존 쪽 텍스트·굵기 복사 거절도 검사했다. Caption·여러 그림의 거절 조건은 코드에서 확인했으며 이번 실행에는 해당 합성 사례를 추가하지 않았다. 전체 Cargo 및 Win32 실메뉴 검증은 미실행이다.
