# NR-18 N014 저장 글상자 두 번째 문단의 방향 선택

기준 `26d2a88f6b54e4fc160bb63197a1954404ef9864`. 제품 P 모달은 현재 선택된 최상위 Rectangle 글상자의 마지막 문단을 연다. 기존의 두 문단 보기 복원 계약에서 마지막 평문 문단의 빈 문자열 조건만 풀었다. 첫 문단은 평문이며 비어 있지 않아야 하고, 잠금·캡션·그룹·회전·주석·복합 문자 서식 제한은 그대로 적용된다. 동일 렌더 주소 하나와 현재 모델 선택, 문서 경로·업무·저장 바이트 지문, 개체 주소와 마지막 문단 텍스트 지문을 확인한다. 기존 보기 레코드 형식과 미저장 초안 타이머 계약을 사용한다.

격리 HWND 표적은 `나😀끝`에서 Win32 UTF-16 anchor/focus `(3, 0)`을 모달에서 만들고 저장된 UTF-8 `(7, 0)`을 확인한 뒤 창을 다시 만들어 실제 P 모달에서 같은 방향을 읽는다. 다른 개체·파일과 새 지문에서 이전 선택을 사용하지 않으며, 새 문서 상태에서 다시 확인한 이후에만 새 범위가 저장되는지 확인한다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_tabs_test::window_table_caption_test::n014_reverse_selection_in_the_saved_second_text_box_paragraph --exact --nocapture --test-threads=1
```

두 문단에 걸친 선택·편집과 정규 설치의 자동복구 타이머, 외부 한글 비교는 이 시험 범위에 들지 않는다.

Windows GNU Rust 1.93.1 및 256패치 준비 엔진 `2d33cc40da36477e`의 오프라인 캐시를 사용했다. 최종 단일 링크 시작 시 가용 메모리는 3,786,532 KiB였다. 격리 데스크톱과 폐기 프로필에서 세 표적이 각각 1건 통과, 0실패, 종료 0이었다.

- `Directed-run.log`는 HWP·HWPX에서 마지막 문단의 역선택과 첫 문단 보존, 취소, 이웃 글상자·다른 파일·개체 잠금에서 선택 미적용, 변경된 같은 경로의 지문에서 이전 선택 무효화와 새 기록을 확인한다.
- `Empty-run.log`는 두 번째 빈 문단의 캐럿을, `Legacy-run.log`는 단일 문단의 다른 프로세스 복원을 각각 두 형식으로 확인한다. 로그는 모두 전용 작업트리의 `build/n014-directed-last/`에 있다.
