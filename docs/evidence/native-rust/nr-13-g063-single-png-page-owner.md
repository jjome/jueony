# NR-13 · G063 단일 PNG 본문 쪽의 원본 식별

기준 `f2734e6d`. `rhwp_wrap::Document::inspect_single_png_body_page`는 읽기 전용이다. 최대 32쪽의 단일 구역·가로쓰기·한 단 문서에서 각 쪽이 명시적으로 분리된 비어 있지 않은 문단 하나에 대응하고 각 쪽의 투영 텍스트가 전체 문단과 동일한 경우만 받는다. 지정한 내부 쪽에서 물리 쪽, 문단 소유자, PNG 개체 주소, UTF-8 앵커, 저장된 내장 자원 위치와 이미지 바이트·크기를 함께 반환한다.

Caption과 복합 소스 문단은 기존 직접 PNG 검사를 통해 거절한다. 추가 그림, 겹치는 표, 글상자, 수식, 사각형과 배경이 있는 쪽은 모델과 쪽 투영을 대조하기 전에 또는 대조하는 동안 거절한다. 이번 후보에는 쪽 내용 붙여넣기나 승인 토큰이 포함되지 않는다. 기존 그림 단독 복제와 텍스트 메뉴는 유지한다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --test pictures -- --test-threads=1 --nocapture
```

위 Cargo 명령은 재현용이다. Windows GNU Rust 1.93.1 및 llvm-mingw에서 준비 엔진 `51a97fdb577378f1`과 패치 254개를 대조하고 `rustc`로 현재 래퍼와 그림 표적을 빌드했다. 출력은 `build/g063-owner`다. 한글 2024와 외부 계정은 사용하지 않았다.

Windows pictures.exe --test-threads=1 --nocapture 3건 통과(3.09초). HWP·HWPX 재열기에서 쪽과 개체 소유자, 원본 문단, 앵커·자원·PNG 바이트와 물리 크기를 대조했다. 다른 쪽·잘못된 개체·복수 PNG의 무변경 거절을 확인했다. 독립 Caption 및 겹치는 표 합성 사례와 원본 쪽 전체 붙여넣기·Undo 실측은 후속이다. 로그는 build/g063-owner/test.log다.
