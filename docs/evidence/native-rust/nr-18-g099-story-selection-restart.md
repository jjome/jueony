# NR-18 G099 머리말·꼬리말 방향 선택 재실행

기준 커밋은 `b4ba077f8a8c8cc972aacb235f458e94b5df95c3`다. 기존 업무별 문서 보기, 파일 전체 지문, 원래 머리말·꼬리말 선언과 표시 쪽을 재사용했다. 같은 파일과 업무에서도 쪽, 원래 선언, 홀짝 범위 또는 대상 종류가 달라지면 저장한 범위를 사용하지 않는다. 문서 내용 및 서식 변경은 파일 지문 불일치로 처리한다.

각주 모달이 쓰는 Win32 방향 선택 추적을 기존 머리말·꼬리말 편집에도 사용한다. 변하지 않은 원문을 확인한 때만 해당 보기 범위를 갱신하고, 취소하면 기존 저장 범위와 문서를 보존한다. 모달을 닫을 때 편집기 소유자와 문서 버전, 원래 선언·문자열을 재확인한다. 파일 지문이 달라졌다면 이전 본문 복귀 위치를 적용하지 않는다. 기존 문서 보기의 머리말·꼬리말 선택과 별도 각주 파일은 각자의 저장 포트를 사용한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native story_selection
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --test native_header_footer story_selection
```

Windows GNU Rust 1.93.1, 기존 준비 엔진 및 격리 TEMP·빌드 출력을 사용했다. 준비 패치 목록 변경이 없고 페이지 캐시 패치의 역적용 검사를 통과했다.

원래 선언과 업무 범위 통합 검사 2건이 통과했다. 합성 두 형식에서 두 번째 구역의 짝수 쪽이 첫 구역의 원래 선언을 가리키는 것을 확인했다. 같은 선택을 홀수 쪽으로 넘기는 경우, 다른 업무, 변경 파일도 거절했다. 각주 재실행 회귀 2건과 기존 머리말·꼬리말 본문 복귀 회귀 1건이 통과했다.

원시 로그는 `build/rhwp-wrap/nr18-g099-bin-story_selection.log`, `build/rhwp-wrap/nr18-g099-stories-story_selection.log`, `build/rhwp-wrap/nr18-g099-bin-footnote_view.log`, `build/rhwp-wrap/nr18-g099-bin-native_story_range.log`에 있다. 실제 사용자 파일·프로필, 물리 입력, 한글 2024 비교, 상속 쪽의 별도 Win32 재실행 자동화는 검사하지 않았다. 상속 쪽의 원래 선언은 파일을 재열어 엔진과 저장 포트에서 검증했다.

최종 Win32 `story_selection` 2건이 통과했다. 두 형식에서 머리말과 꼬리말의 역방향 선택 4개 및 접힌 캐럿 2개를 확인했다. 취소하면 직전 저장 범위, 문서 리비전 및 원본 바이트가 유지됐다. 정상 종료 후 별도 프로세스에서 원래 문서의 모달을 다시 열어 범위와 방향을 확인했다. 그 뒤 수정된 양형식 파일을 같은 경로에 두었을 때 이전 범위를 거절했다.
