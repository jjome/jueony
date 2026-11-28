# NR-26 119차 독립 검수

중앙 기준 `e76de0a992ada96dca0dc8d16d7186f289c40c83`, 정규 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. Windows GNU release locked/offline/jobs 1로 네 폐기 범위를 한 mutable target에서 순차 실행했다. 정규 엔진 및 비오버레이 사본의 파일 SHA-256과 실험 엔진의 예상 경로 차이를 확인했다. 이전 원시·봉인 파일 127개는 전후 동일했다.

## R04 정규 앱 공개 오류

원본 후보 `e6db7642bf279fb4be9f4adfb522277790f4222a`, 동결 `5845444c6855492b98cb4e0bad20de2374da1b1d`, 트리 `83451207c35cf69320c2f871277082bac8c6ed51`. 앱 `--test native_table_flow`의 등록 `r04_invalid_table_dimensions_are_invalid_range_in_both_formats --exact` 1건 종료 0. HWP/HWPX 모두 (0,1), (1,0), (1,257)에 대해 일반 및 명시 폭 삽입이 `InvalidRange`를 반환했다. 바이트 불변·Undo 없음, 정상 삽입 한 revision과 Undo 대조도 통과했다.

정규 엔진·래퍼는 해당 폐기 경로에서 `fresh=false`였다. 봉인 EXE SHA-256 `7bd583615318aeb1a9e13bd9b742f2204d7fdb2a291c39ec20251185b7e4096a`, 결과 SHA-256 `2ee0e4389807abb2fd8410674a9bb69b5bd7a77138cb168f6a5598d36b0d4bed`. 원시 `build/nr26/batch119-r04`.

## N007 두 쪽 제목 행 거절

후보 `eca391152fdfdaf8ee29152454afc95af5f1547b`, 동결 `3ef9acd8ac477181a8b0f07d6dd253d5e77a9f67`, 트리 `fbcf15b946c6394de639638895d4aab39c67c08e`. 별도 정규 259 래퍼 `--test table_pagination`의 `n007_two_page_last_empty_title_rejects_without_changing_either_fragment --exact --nocapture` 1건이 실행돼 종료 101이었다.

첫 HWP 시료의 재열기 2쪽 단언을 통과했다. `tests/table_pagination.rs:185:9`에서 생성 전에 보관한 본문 표 주소(구역 0·문단 1·control 0)를 재열기 결과에서 찾지 못했다. 실제 반환은 빈 목록이었다. 삭제 호출, 두 fragment의 거절 후 무변경, HWPX는 미도달이다. 다른 재열기 주소는 계측하지 않았다. EXE SHA-256 `982aa5099df1464593c72cfcc06762a90d389fa4f1a52b3c69f6da167b3db556`, 최초 stderr SHA-256 `3a0831d3c8a8a306ac04efeb93324b72dab22b0d0e304db3dd82b5a4b615aa1d`. 원시 `build/nr26/batch119-n007`.

## G099 두 문단 읽기 전용 투영

별도 정규 259 래퍼에 SHA-256 `f4613449cf140cf36c13923c7a1085bc8c799b2a1d1b801003fd66df152d7b2b`로 확인한 패치를 적용했다. 엔진 자체는 정규 259와 동일했다. 봉인 EXE SHA-256 `81ab858fd055e7a305da3ae75565001adcc9251ed3942edba80ab82ca4cfd996`.

| `rhwp::story_selection::tests` exact | 실제 실행 | 종료 |
| --- | --- | --- |
| `g099_two_paragraphs_preserve_logical_direction_and_separator` | 1 | 0 |
| `g099_direct_header_footer_and_root_footnote_project_in_both_formats` | 1 | 101 |
| `g099_two_paragraph_views_reject_an_extra_paragraph_or_opaque_payload` | 1 | 0 |

양형식 표적은 첫 HWP의 직접 머리말·꼬리말 투영 검사를 통과했다. 두 각주 주소를 얻은 뒤 첫 루트 각주의 `two_paragraph_story_view`가 `None`이어서 `story_selection.rs:246:68`의 `rendered root two-paragraph footnote`에서 중단했다. 정확한 내부 거절 분기는 출력되지 않았다. 후속 각주 본문·원본 바이트 단언과 HWPX 진행은 미도달이다. 최초 stderr SHA-256 `6fdc794fa068210da4afc38a010689599cc8e241c911e9198ed39d6774669262`, 결과 SHA-256 `c84d4c8e5a6e6d601b3444e14ed4654d6f668aa103b0c166ab908397224d8f15`. 원시 `build/nr26/batch119-g099`.

## G132 opt-out / opt-in

분리 259의 패치 SHA-256 `e72c33284d2171c617e9023f6ee5fa12cf271f5156b368ad301351f22671b0fb` 적용 전 검사 및 적용 성공. acceptance probe SHA-256 `438b61b69dd4a6042fcf429a13a1deddc3a0c4d26a595e812e91ad9f3d7997b8`, 비교 스크립트 SHA-256 `6a834150ea833f4c2cabad91caee98ba4a2f60958d681c777f9765623a5e8436`. 해당 새 rhwp rlib SHA-256 `8590f0ccb7092b4757b60de7963948f7d064b3c74dbf7fa3f6c1e529bd5fc14c`와 같은 Cargo 기록의 serde_json SHA-256 `c3b4763862567f186a035214aa7630d6c6d454c9f9327d502bd6bd4ae064b21f`를 직접 링크했다. 빌드·링크 종료 0. EXE SHA-256 `d548298d2a8aa1d5ed19598c380aa04bddfc69034663064a1db706b71f7e5e5f`. B93 두 합성 입력은 전후 동일했다.

- 같은 EXE의 opt-out은 기본/캡션 × 병합/분할 네 조합의 `done=true`까지 갔고 종료 0이었다.
- opt-in은 첫 기본/병합의 `probe.rs:222:9`에서 live와 같은 형식 재열기의 네 앵커 일치 단언에 실패했다. 선행 두 앵커는 같았고 후행 두 Y는 재열기에서 각각 4 DIP 작았다. 실패 이전에 witness 포착 또는 cap/paint 사용 표식은 없었다. 내부 witness 거절 조건 하나를 이 출력만으로 확정할 수 없다. 다른 세 opt-in 조합과 비교 스크립트의 후속 cap/A-B 판정은 미도달이다.
- 비교 스크립트 종료 1. 별도 opt-in 프로세스로 같은 최초 실패를 확인했고 종료 101이었다. 원래 및 재실행 원시는 분리했다. guard는 기존 상태다.

원시 `build/nr26/batch119-g132`. 최초 opt-in stderr SHA-256 `628486c8e73205cb00d4a410213a5368788076b192944f761c913d476a35c281`, opt-out stderr SHA-256 `76512d1539301bac1a52b2dc766e7b5ec6904e22f2816752c4d77006b38ba648`.

중앙 작업트리에는 N007·G099·G132 원시와 봉인 실행 파일을 `build/nr26/preserved-batch119-independent`의 각 하위 폴더에 보관했다. R04 입력 오류 변경은 [공개 오류 검증](nr-02-r04-invalid-table-dimensions.md)과 함께 반영했다. N007은 재열린 표의 실제 주소로 시료를 재검증하고, G099는 머리말·꼬리말과 각주 시험을 분리한다. G132는 기존 가드를 유지하면서 소유 증명이 거절되는 최초 조건을 계측한다.
