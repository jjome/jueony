# NR-15 본문 개체 조회

`Document::body_objects`는 한 본문 문단의 최상위 표, 그림, 도형, 글상자, 그룹, 수식, 차트, OLE를 컨트롤 순서대로 조회한다. 문단이 있으면 빈 목록을 반환할 수 있고 문단이 없으면 `None`을 반환한다. 도형이 소유한 내부 텍스트 영역을 글상자로 분류한다. 조회 결과에는 저장된 크기·오프셋, 글자처럼 취급 여부, Z 순서, 잠금 상태와 캡션·내부 텍스트 문단 수가 포함된다.

현재 범위는 B064, B071, B072, B074, B076, B079, B174–B178의 개체 식별과 일부 속성 조회다. 차트 데이터와 수식 스크립트, 캡션 텍스트 및 방향, 중첩 주소, 개체 쓰기와 그룹 조작은 후속 계약에서 다룬다.

## 재현

```powershell
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --lib rhwp::objects::tests
```

검증된 Windows GNU 엔진 캐시를 연결한 `rustc --test`의 `rhwp::objects::tests` 필터에서 1건 통과했다. 빈 문단, 없는 문단, 글상자·수식을 HWP와 HWPX로 각각 저장한 후 재열어 조회하는 경로를 검증했다. 차트·OLE·캡션·그룹의 실문서 검증은 남아 있다. 엔진 준비 및 캐시 정보는 [PNG 선택·크기 변경 검증](nr-15-picture-selection-resize.md)에 있다.
