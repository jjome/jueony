# NR-04 작업 12 · G110 구역 간 본문 읽기 경계

기준 `785e56e7db22eaac764ed7a4e6148c9e80609ad8`. 공개 래퍼 `Document::read_body_section_span`은 서로 다른 구역의 순서 있는 두 UTF-8 끝점과 그 사이 가로 일반 본문을 검증한다. 반환값은 검증한 문서의 불변 참조를 보유한다. 원본 순서의 일반 텍스트에는 문단과 구역 경계마다 CRLF 하나가 들어간다. 강조는 요청한 쪽에서 본문 소유자·구역·문단·런 원문이 일치하는 가시 텍스트에만 반환한다. 빈 구역이나 문단에 실제 텍스트 런이 없다면 표시 조각도 없다.

구역 간 기존 본문 복사·강조 포트와 붙여넣기의 거절 규칙은 유지된다. 새 API는 동일 구역 `BodySelection`이나 수정 권한으로 연결되지 않는다. UI 선택·편집·잘라내기·붙여넣기·서식 연결과 실제 HWND 검증은 이번 범위 밖이다.

```powershell
cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --test body_section_span --offline --locked -j 1 -- --nocapture --test-threads=1
```

Windows GNU Rust 1.93.1, 기존 LLVM MinGW 및 전용 캐시를 사용했다. 준비 엔진 `2d33cc40da36477e`의 256패치 모두 기준 파일과 SHA-256이 일치했다. 시험은 종료 코드 0, 1건 통과, 0실패. 같은 합성 세 구역 문서의 HWP·HWPX 재열기에서 빈 문단 두 개가 들어 있는 중간 구역, 혼합 Unicode 원문 순서, 쪽별 강조 UTF-16 길이 `[4, 0, 1]`, 역순·잘못된 UTF-8·존재하지 않는 끝점 거절, 중간 표 거절과 기존 구역 간 붙여넣기 거절을 확인했다. 직렬화된 시료의 빈 구역에는 빈 문단이 있으며, 문단 0개로 저장된 외부 문서는 시험하지 않았다. GUI 링크는 시작하지 않았다.

실행 로그 `build/nr17-restart-2e837f77/g110-read-only-section-span.log` SHA-256 `6ea89df0aa7fb18a099e03cad937c6e7ffa577c6bdf4f2850319931687b4c5dd`.
