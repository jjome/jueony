# NR-05/09 DirectWrite 레이아웃 재사용 경계

제품 기준은 `a5accd6818c1192a895b07d2a7edf018080821b1`이다. `render/text_formats.rs`는 크기·글꼴·가중치·기울기별 DirectWrite 포맷을 재사용한다. `render.rs::TextSpan::with_formats`는 같은 쪽이 다시 그려져도 UTF-16 변환, `CreateTextLayout`, 밑줄 설정 및 줄 기준선 조회를 반복한다. 위치는 별도로 배치되므로 같은 텍스트의 스크롤 재그리기에서 레이아웃을 재사용할 여지가 있다. IME 조합은 같은 포맷 경로를 사용하지만 배치 계산과 히트 테스트가 별도다.

[독립 프로브](nr-09-dwrite-layout-probe.rs)는 고정 기준의 `TextFormats`와 실제 Windows DirectWrite를 사용한다. 73개 합성 쪽 모델, 쪽당 48개의 서로 다른 한글·ASCII·보조 평면 문자 혼합 글줄, 밑줄 켜짐/꺼짐 및 100%/125% 배율이다. 각 쪽에서 레이아웃을 보존하고 4회 비교하며 실행 순서는 쪽마다 반대로 바꾼다. 두 경로의 기준선, 줄 높이, 끝 문자 히트 위치와 크기, 밑줄 상태를 비트 단위로 대조했다. 실행 3회 모두 73쪽, 실행당 14,016회 재생성 대조가 종료 코드 0이었다. 초기 준비는 각 쪽의 레이아웃 48개다.

이 표본은 HWP/HWPX 포트나 HWND 프레임을 호출하지 않는다. 실제 문서에서 같은 글줄이 재사용되는 빈도, 메모리 비용, 픽셀과 IME·장치 재생성은 미검증이다. 제품 후보를 검증하려면 본문 쪽·문서 리비전·포맷 변경, 글꼴 컬렉션, 크기·배율·치수 및 밑줄을 재사용 경계에 반영하고 스크롤·선택·재조판·Undo에서 픽셀과 좌표를 대조해야 한다. 이번 커밋은 제품 렌더러나 공용 창을 변경하지 않는다.

Rust 1.93.1 Windows GNU에서 기존 `package-27e4b1bc` 릴리스 캐시의 `libwindows-c0b6f1ca2fec9c43.rlib`를 읽기 전용으로 사용했다. 전용 무시 경로에 프로브를 `main.rs`로 그리고 제품 `text_formats.rs`의 테스트 모듈 전까지를 같은 이름으로 복사했다. `rustc --edition 2024 --target x86_64-pc-windows-gnu -O`에 기존 LLVM MinGW 링커, 릴리스 target·host의 `deps` 검색 경로, `--extern windows=<위 RLIB>`를 지정한다. 링크 당시 가용 메모리 4,260,122,624바이트였고 독립 프로브만 링크했다.

각 실행의 시스템 CPU는 67.17%, 94.70%, 95.71%, 빌드 개수는 각각 2→2, 2→2, 2→5였다. 시간 수치를 성능 비교에서 제외한다. 로그 경로는 `build/rhwp-wrap/nr09-dwrite-a5accd68`이다.

| 파일 | SHA-256 |
| --- | --- |
| `probe.exe` | `2fee448ed67163aabca4ca1ccdaf912db4bde02db9889cef25571ca995f8f333` |
| `run-1.csv` | `38cf4c769d5b25ae516bf1d65a02a8cffc1b3d2418414386f597d1b86b7d96b8` |
| `run-2.csv` | `861ff8170df3437461e06128eacfd897d497c386c4ca11ccbf0f085fe7469553` |
| `run-3.csv` | `fc3b355496f95b45252090932a8ba5a3254db47e13ce8d59ac0686bd8d1d1ada` |
