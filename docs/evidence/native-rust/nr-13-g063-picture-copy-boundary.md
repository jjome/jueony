# NR-13 · G063 그림 포함 본문 쪽 복사 경계

기준 `ed408191`. 기존 쪽 소유권 검사는 직접 개체를 포함한 문단을 거절한다. 래퍼의 `inline_png_for_cut`는 단순 인라인 PNG의 바이트를 읽고 Caption·잠금 등 복합 속성을 거절한다. 크기와 그림 주소는 별도로 읽을 수 있다. 하지만 `insert_inline_png`는 기존 자원 참조를 받지 않고 새 바이너리 자원 위치를 계산해 삽입 후 그 새 ID를 요구한다. 같은 PNG 바이트의 재삽입으로 원본 자원 참조 복제를 보장할 수 없어 제품 포트와 메뉴는 그대로 유지했다.

새 회귀는 합성 3쪽 문서 가운데에 직접 PNG 하나를 배치한다. HWP·HWPX에서 같은 문서의 텍스트·굵기 복사와 별도 문서의 텍스트 복사를 거절하고, 원본과 대상의 바이트 및 Undo 이력이 그대로인지 확인한다. 원본 재열기에서는 PNG 바이트, 물리 크기, 인라인 속성, 문단·개체 주소와 가운데 쪽 배치를 대조한다. Caption 복제, 리소스 공유, 성공 복제의 단일 Undo는 미검증이며 지원 범위에 추가하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

Windows GNU Rust 1.93.1 및 llvm-mingw로 현재 래퍼·앱·테스트를 직접 컴파일하고 준비 엔진 `51a97fdb577378f1`의 오프라인 캐시를 사용한다. 실행 경로는 `build/g063/copy-tests.exe --test-threads=1 --nocapture`, 로그는 `build/g063/test.log`다. 위 Cargo 명령은 재현용이다. 실제 사용자 환경과 Win32 메뉴는 이번에 사용하지 않았다.

Windows 실행에서 G060–G063 4건이 통과했다(17.54초). 준비 매니페스트의 패치 254개 이름과 SHA-256을 대조했다.
