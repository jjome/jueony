# NR-23 R11/G088 인라인 PNG 매크로 승인 후 원본 변경

기준 `1e529ba12bd381f0322d1accbd5aac018b185f8f`. 인라인 PNG 승인 재생과 기록에는 기존 편집기·리비전과 하나의 PNG 소유·바이트·크기 확인이 있었지만 Windows의 연결 파일 검증 호출이 빠져 있었다. 기존 `check_bound_source`를 대상 변경과 게시 콜백 전 두 승인 진입점에 연결했다. 매크로 직렬화, 스키마, 명령 허용목록과 비연결 작업의 동작을 유지한다.

기존 v1 표적은 옛 정의를 다시 열고, v1에서 미지원 명령을 거절하며, 승인 뒤 오래된 리비전과 외부 원본 변경, 한 번의 Undo를 검사한다. 기존 PNG 표적은 단일 대상, 동명·다른 주소 거절, 게시 실패 원복을 검사한다. 이번 보강은 각 HWP·HWPX에서 승인 후 원본 바이트를 교체해 재생·기록 모두 `ChangedSource`로 실패하는지, 게시 콜백·Undo가 생기지 않는지, 문서·개체·레시피와 외부 원본이 그대로인지 확인한다.

B079 후보는 첫 문단 수동 메뉴에서 개체 텍스트 편집을 호출하며 대응 매크로 명령을 추가하지 않는다. N006 후보는 수동 판정과 별도로 기존 이모지 포함 녹음 판정을 유지한다. 기존 스키마 27의 `NestedCaptionChange::valid`도 기존 이모지 한글 판정을 사용한다. 두 후보는 이 기준에 포함돼 있지 않아 연결 범위를 소스로 대조했다. 합류 바이너리의 실제 호출은 실행하지 않았다.

Windows 정확 필터는 `macro_store::tests::n038_single_inline_png_resize_recipe_preserves_source_and_history`와 기존 `macro_store::tests::r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats`다. `--lib -- --exact --test-threads=1 --nocapture`로 각각 실행한다. `git diff --check`만 수행했으며 Cargo·링크·실제 실행은 검증 대기다.
