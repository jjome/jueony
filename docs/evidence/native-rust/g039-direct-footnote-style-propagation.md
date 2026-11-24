# G039 직접 본문 각주의 스타일 모양 전파

기준 `fc417d813c00021b43514247951aa37a970057ae`, 준비 엔진 `51a97fdb577378f1`. G038 스타일 순서 이동과 구분해 정의에 연결된 글자·문단 모양 전파만 확인했다.

합성 입력에는 직접 본문 각주 두 개와 보호된 표 셀 하나가 있다. 대상 각주는 기존 각주 스타일의 글자·문단 모양을 상속하고 마지막 글자에 직접 글자 모양을 사용한다. 이웃 각주와 보호 셀은 대상과 같은 기존 모양 자원을 가리키는 별도 스타일에 연결했다.

HWP·HWPX별 원본을 고정 엔진의 기존 `HwpDocument::update_style_shapes`에 열어 대상 각주 스타일의 글자 크기를 100 HWPUNIT 늘리고 가운데 정렬을 지정했다. 같은 형식으로 내보낸 뒤 `rhwp-wrap`으로 열고, 다시 같은 형식에 저장한 바이트를 독립 문서로 열었다.

- 대상 각주에 새 CharShape와 ParaShape가 전파됐고 마지막 글자의 직접 서식은 보존됐다. 새 자원은 각각 1개였다. 기존 글꼴·글자 모양·문단 모양과 비대상 스타일의 지문이 일치했다.
- 이웃 각주와 보호 셀의 기존 모양 참조 및 원문을 확인했다. 보호 셀 쓰기는 `UnsupportedContent`였고 거절 전후 저장 바이트가 일치했다.
- 래퍼의 각주 뷰 값에서 대상 UTF-8 선택 범위를 찾아 수정했다. 대상 각주의 원문과 반환 앵커만 지정된 소유자에 연결됐고 이웃 각주와 보호 셀은 유지됐다. 체크포인트 복원 후 바이트는 실패 검사 전과 일치했다. 두 원본 바이트도 일치했다.

Windows GNU Rust 1.93.1, 오프라인 Cargo 캐시, 격리 `TEMP/TMP/APPDATA/LOCALAPPDATA` 및 기존 격리 타깃을 사용했다.

| 명령 | 결과 | 로그 |
| --- | --- | --- |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 3 --lib g039 -- --nocapture` | 1건 통과. HWP·HWPX 포함 | `build/g039/roundtrip.log` |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 3 --lib` | 109건 통과 | `build/g039/wrapper-lib.log` |

기존 경로가 지정 범위를 충족해 제품 코드를 수정하지 않았다. 스타일 모양 변경은 엔진의 기존 WASM 공개 메서드를 Windows Rust 테스트에서 직접 호출했다. 네이티브 각주 검증은 공개 래퍼의 뷰 범위·앵커에 한정한다. Win32 실제 선택 UI, 별도 네이티브 스타일 모양 변경 명령, 머리말·보호 그룹, 독립 한글은 이번 범위 밖이다.
