# NR-11 G113 문서에서 확인한 언어별 TTF 증표

기준 `10892a5eddd9755d976d85a02a16c7f86acb7c35`. 대표 설정 스키마 1의 일곱 이름은 그대로 읽어서 기존 선언을 찾는 데 사용한다. 정규 **선택의 대표 글꼴 저장**에서 현재 문서와 선택을 재검증한 뒤, 실제 글자 모양의 각 슬롯 ID로 문서의 같은 언어 테이블을 조회한다. 확인된 단순 TTF가 한 개라도 있으면 스키마 2에 일곱 슬롯의 확인 상태를 추가한다. 모든 슬롯이 미확인이면 기존 형식을 유지한다. 이름 전용 저장 호출은 증표를 만들지 않으며 프로필의 기존 잠금·스냅샷 비교·원자 교체를 사용한다.

증표는 명시적으로 TTF인 단순 얼굴만 인정한다. REP/HFT/미확인 종류, 임베딩과 참조 데이터, 대체·기본 얼굴이나 유형 정보, 재생성 바이트와 일치하지 않는 기존 HWP 얼굴 레코드는 제외한다. 종류 조회는 문서나 글꼴 테이블을 수정하지 않는다. 시스템 글꼴과 폰트 파일을 조회하거나 저장하지 않는다. 이 증표는 현재 적용 경로에서 생성 권한으로 소비되지 않는다.

대상 B의 한 슬롯에 새 선언을 추가하려면 HWP 원본 FACE_NAME 및 언어별 ID 매핑을 함께 바꾸면서 나머지 원본 DocInfo를 보존하고, 글자 모양 갱신과 한 체크포인트로 게시하는 래퍼 편집이 필요하다. 기존 엔진 도우미는 이름을 일곱 테이블 전체에 추가하고 HWP raw stream도 그 가정으로 갱신한다. 이 후보는 해당 도우미를 호출하지 않으며, 기존 대상에 없는 이름을 적용할 때의 거절을 유지한다. 타입 증표만으로 대상의 종류 충돌과 HWP 왕복 안전을 대체할 수 없다.

## 정확 표적

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --lib g113_new_ttf_declarations_and_language_references_survive_both_formats
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --lib representative_font_v1_preserves_names_without_ttf_proof_and_v2_reopens_exact_slots
```

래퍼 시험에 기존 양형식 왕복의 TTF 판별과 REP 증표 거절을 추가했다. 설정 시험은 v1 이름 조회와 증표 없음, v2의 슬롯별 증표 재열기 및 오래된 설정으로의 덮어쓰기 거절을 단언한다. 다음 단계의 양형식 A→B 새 선언·한 Undo·원본 및 인접 참조 검증은 이전 계약에 있다. [신규 선언 계약](nr-11-g113-typed-font-declaration-contract.md)

`git diff --check` 통과. 40차 동안 새 Cargo·전체 앱 링크나 위 Rust 시험 실행을 시작하지 않았다. upstream, 다른 프로필, 시스템 글꼴은 변경하지 않았다.
