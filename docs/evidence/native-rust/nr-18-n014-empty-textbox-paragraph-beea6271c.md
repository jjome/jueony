# NR-18 N014 저장 문서의 빈 글상자 마지막 문단 캐럿

기준 `beea6271c3bb7b945d7787ffc87d94e2f0cc8e9a`. 기존 P 명령은 선택한 본문 글상자의 마지막 문단만 연다. 이 범위에서는 같은 정상 진입점으로 직접 배치된 정방향 Rectangle 글상자에서 첫 평문 문단이 비어 있지 않고 두 번째 평문 문단이 비어 있을 때 캐럿을 복원한다. 마지막 문단의 유효한 UTF-16 위치와 방향 쌍은 `(0, 0)` 하나다. 기존 글상자와 같은 잠금·회전·반전·그룹·캡션·혼합 모양·주석 검사를 적용하고, 표시된 쪽의 유일한 렌더 주소와 현재 개체 선택을 검증한다.

저장 문서의 기존 보기 레코드는 경로와 업무, 파일 콘텐츠 지문, 본문 주소와 컨트롤 인덱스, 문단 문자열 지문을 사용한다. 정확히 두 문단이며 마지막 문단만 비어 있는 경우에만 새 분기가 열리므로 레코드 형식은 유지된다. 모달 확인 시 문서와 선택을 다시 확인하며, 문서가 편집되거나 보기 지문이 바뀌면 기존 위치 기록을 쓰지 않는다. 창 재생성 때 사용자가 같은 개체를 다시 선택해 P를 눌러야 복원이 적용된다.

G091의 1초 자동복구 타이머는 미저장 초안을 위한 별도 경로다. 이번 변경은 저장 문서의 P 모달 확인에서 쓰는 보기 레코드에만 적용된다. 기존 단일 문단 자동복구와 초안 스키마가 유지된다. 두 문단을 가로지르는 역선택, 정규 설치 Known Folder에서의 타이머 게시 및 외부 한글 비교는 이번 표적에 포함되지 않는다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_tabs_test::window_table_caption_test::n014_empty_last_text_box_paragraph_restores_for_the_exact_saved_document --exact --nocapture --test-threads=1
```

실행에는 Windows GNU Rust 1.93.1과 준비 엔진 `2d33cc40da36477e`(256패치)의 검증된 오프라인 의존성을 사용했다. 최종 단일 링크 시작 시 가용 메모리는 4,483,268 KiB였다.

- 새 표적 1건 통과, 종료 0. HWP와 HWPX에서 모델의 첫 문단 `가😀다`와 빈 마지막 문단, 취소 후 레코드 미생성, 확인 후 정확한 캐럿 기록, 원본과 문서 리비전 유지, 창 재생성 후 조회와 실제 P 모달, 다른 개체 주소·동일 바이트의 다른 파일·외부 변경 파일 거절을 확인했다.
- 기존 `textbox_view_restores_in_a_new_process_in_both_formats` 1건 통과, 종료 0. HWP의 방향 있는 선택과 HWPX 캐럿의 새 프로세스 복원을 재검증했다.
- 원시 기록은 작업트리의 `build/n014-empty-textbox/Dpi-run.log` 및 `Legacy-run.log`에 있다. 최초 두 실패는 각각 합성 XML 삽입 기준과 창을 다시 만들 때 시험 스레드에 남은 WM_QUIT에 있었고 최종 하니스에서 수정했다.
