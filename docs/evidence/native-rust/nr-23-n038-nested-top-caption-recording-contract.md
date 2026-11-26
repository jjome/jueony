# NR-23/N038 중첩 표 위쪽 캡션 끝 글자 기록 계약

기준 `01b1fe6e334bac5f8a83e4bcee0af5ffd29c60fe`, 수동 편집 원형 `581980059`. 범위는 한 쪽에 표시되는 가운데 정렬의 직접 소유 위쪽 캡션 한 줄에서 끝 ASCII 영문자 한 개를 추가하거나 삭제하는 경우다. [수동 편집 근거](../nr-12-n006-top-caption-split-owner.md).

## 현재 계약과 구현 경계

- `apps/editor-native/src/preview/nested_table_read.rs`의 `NestedTableReadTarget`과 `read_nested_table_target`은 현재 선택의 편집기, 업무·스레드, 문서 버전, 쪽, 중첩 셀 주소를 다시 확인한다. 이는 열린 문서의 승인 수명에 적합하다. `NestedCellAddress`의 최외곽 문단과 셀 경로는 각 문서 내부의 순서 주소다.
- `apps/editor-native/src/jueony.rs`의 `read_nested_top_caption_for_end_edit`는 문자열만 반환한다. 공개 `PageTextRun`은 서식과 경계가 있지만 소유 경로가 없고, `TableCellPage.right_captions`는 이 위쪽 분할 런을 내보내는 포트가 아니다.
- `engine/rhwp-wrap/src/rhwp/table_projection.rs`의 `replace_nested_caption_checked`와 비공개 `nested_caption_edit_layout`은 후보 자체의 승인 전후 소유·세 런·서식·배치를 비교한다. 현재 열린 형식으로 재열고 검사에 실패하면 래퍼 체크포인트를 되돌린다. 이 검사는 다른 후보의 원문과 경로가 같아도 **기록 당시의** 캡션 모양이나 배치가 일치하는지 판정할 증거를 호출자에게 돌려주지 않는다. 같은 주소·문자열만 기록하면 동일 문서 안의 보존 검사를 문서 간 일치 검사처럼 사용하게 된다.
- `apps/editor-native/src/domain/services/nested_cell_find.rs`의 끝 글자 편집은 `record_optional_change`로 문서 편집 이력 하나를 기록한다. 업무 파일 게시 실패까지 함께 되돌리는 `publish_recorded_edit` 경계에는 연결되어 있지 않다.

따라서 이번 후보는 매크로 스키마와 제품 동작을 변경하지 않는다. 다음 최소 단계는 기존 분할 런 검증에서 **검증된 소유 경로, 원문, 해석된 서식과 배치**의 안정된 비교값만 내부 읽기 포트로 노출하는 것이다. 일반 페이지 텍스트에서 문자열로 런을 다시 찾거나 로컬 스타일 ID를 그대로 비교하는 방식은 이 경계를 충족하지 못한다. 값이 마련되면 기존 끝 글자 setter를 `domain/services/editing.rs`의 `publish_recorded_edit`로 감싸고, 명시적으로 선택된 후보를 같은 형식에서 검토하는 단일 로컬 명령만 등록할 수 있다. 기록은 동명 후보 탐색이나 AI 호출을 시작하지 않아야 한다.

## 재현 및 결과

기존 Windows 하니스 `editor-master-variable-layout-tests.exe` (SHA256 `f8f80b23035a827be28b9196baf580712f064b04512b84df3e3a118a11f3da54`)를 사용했다. 하니스의 기준 `bfb7ac26a`에 `581980059`가 포함되며, 그 기준부터 `01b1fe6e3`까지 아래 테스트 파일과 캡션 소유·편집 포트 및 래퍼 파일에 차이가 없음을 Git으로 대조했다.

`editor-master-variable-layout-tests.exe --exact window::window_selection_read::tests::<함수> --test-threads=1 --nocapture` 실행 결과 두 표적이 통과했다. 로그는 `build/rhwp-wrap/nr23-g088-columns/n038-caption-contract-<함수>.log`에 있다.

- `native_n006_edits_positioned_caption_after_approval` (7.01초). HWP·HWPX 위쪽 끝 글자 추가·삭제와 기존 방향, 승인 취소·잘못된 값·원본 교체·업무·보호 변경, 같은 형식 재열기와 Undo/Redo를 대조했다.
- `native_n006_reads_only_the_selected_nested_caption` (1.22초). 선택한 캡션 읽기 소유 경계 확인.

이 결과는 기존 수동 편집과 읽기의 회귀다. 새 업무 기록·다른 문서 후보 재생·기록 게시 실패는 미구현이며 실행하지 않았다. 검증된 캐시를 재실행해 새 링크는 시작하지 않았다.
