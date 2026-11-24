# G113 새 TTF 선언과 언어별 본문 참조

기준 `a9741abaf109d03f29804e6949d8295a74478a87`. 로컬 준비 엔진 `51a97fdb577378f1`의 원본 커밋과 패치 254개 해시를 확인했다. [기존 구현 기록](../../139-basic-editor-parallel-plan.md)은 새 TTF 선언과 기존 미지원 종류 차단을 구분한다.

| 경계 | 확인한 동작 |
| --- | --- |
| 사용자 글꼴 목록 | `RepresentativeFonts`는 언어별 이름 7개를 프로필에 저장한다. 적용 시 현재 문서의 언어별 선언을 조회하여 이름을 ID로 해석한다. 최근 글꼴 목록도 언어와 이름을 저장한다. |
| 공용 본문 편집 포트 | `Jueony::set_body_font_ids` → `Document::set_body_font_ids`. 각 슬롯은 해당 언어 테이블의 ID만 받으며 편집 대상의 글자 모양 참조가 바뀐다. 프로필 목록이나 문서 글꼴 테이블에 새 항목을 만드는 API는 이 경로에 없다. |
| 기존 엔진 선언 명령 | `find_or_create_font_id_native`로 두 합성 이름을 등록했다. 재호출은 기존 선언을 반환한다. 설치나 임베딩 없이 TTF 선언 메타데이터를 만든다. 각 언어의 참조는 `font_declarations`에서 독립적으로 얻었다. |
| HWP | DocInfo의 언어별 FACE_NAME 레코드와 글자 모양의 7개 ID를 사용한다. 합성 선언의 FACE_NAME 종류 비트는 1이었다. |
| HWPX | 헤더의 언어별 글꼴 목록과 `fontRef`를 사용한다. 합성 선언을 재열어 `TTF` 종류를 확인했다. |

합성 본문 `한A字あ📝 끝`의 앞 다섯 글자에 두 새 선언을 슬롯별로 교차 적용했다. 각 형식 자체로 열고 편집한 뒤 같은 형식에 저장·재열었다. 재열기에서 본문 전체, 선택과 인접 문자열의 일곱 ID, 기존·신규 글꼴 레코드 전체를 비교했다. 잘못된 단일 슬롯은 `InvalidRange`로 거절되고 편집 전 저장 바이트와 자원 지문을 유지했다. 문서 원본은 메모리 바이트로만 취급했다. 별도 `REP` 선언은 HWP 변환에서 `ContentLoss`로 거절되고 HWPX 사본에 보존됐다.

Windows GNU Rust 1.93.1에서 기존 로컬 Cargo 캐시로 실행했다. 타깃 디렉터리는 격리 worktree의 `build/rhwp-wrap/g113-target`이며 `CARGO_PROFILE_TEST_DEBUG=0`을 사용했다.

| 검사 | 결과 | 로그 |
| --- | --- | --- |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 4 --lib g113` | 1건 통과. HWP·HWPX 편집 및 재열기와 REP 거절 포함. | `build/rhwp-wrap/g113-roundtrip.log` |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 4 --lib` | 104건 통과. | `build/rhwp-wrap/g113-wrapper-lib.log` |

이 계약에서 제품 코드 수정은 필요하지 않아 회귀와 증거만 추가했다.

프로필·목록·앱 포트 연결은 소스 대조 범위다. Win32 메뉴와 실제 프로필, 글꼴 렌더링 및 임베딩, 독립 한글 검증은 이 범위에 포함하지 않았다.
