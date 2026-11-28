# NR-16 N020 문단 스타일 이름 대화상자의 소유자와 입력

기준 `87ef66bd6148b0e3a7286118d2de3278d6842d11`. 메뉴 1515의 일반 `새 문단 스타일` 모달을 사용한다. `DialogBoxIndirectParamW`가 만든 실제 소유 관계, 비활성 부모, 활성 모달, EDIT 포커스를 격리 HWND에서 관측한다.

같은 폐기 데스크톱의 독립 보조 HWND로 포커스를 옮겨 문자를 보내고 Enter를 전달한다. 모달은 열린 채 입력값이 비어 있어야 한다. 모달을 다시 활성화하고 실제 EDIT에 UTF-16을 전달한다. Escape는 취소를, 확인 버튼 포커스에서 Space는 적용을 거친다. 승인 직전 별도 합성 업무 또는 탭으로 바꾼 경우에는 같은 키를 받아도 캡처한 서식 대상이 달라 문서 변경이 거절된다. 닫은 뒤 부모가 다시 활성화 가능한 상태와 포커스, 원래 리비전 또는 단일 적용, 합성 원본 파일을 확인한다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_body_style::tests::n020_style_modal_routes_keys_to_the_owned_dialog_and_rechecks_context --exact --nocapture --test-threads=1
```

키는 격리 소유 HWND에 전달한 합성 Win32 메시지다. 물리 키보드, SendKeys, 실제 한글, 외부 Computer Use 창 바인딩과 Windows 전경 활성화 정책은 시험하지 않는다. 한글 비교에서는 별도로 부모/모달의 native HWND와 활성 팝업, 실제 키 대상, Esc·Enter 후 부모 복귀 및 문서 보존을 관찰할 수 있다. 이전 한글 활성화 실패의 원인이나 재현 판정은 이 시험과 별개다.

최종 격리 HWP·HWPX 표적은 1건 통과, 0 실패, 종료 코드 0이다. Windows GNU Rust 1.93.1, 준비 엔진 `2d33cc40da36477e` 오프라인 캐시를 사용했다. 마지막 단일 링크 시작 시 4,370,032 KiB가 가용했다. 처음 두 실행으로 초기 포커스가 반드시 EDIT라는 가정과 Enter가 포커스된 비기본 단추를 승인한다는 가정이 깨졌다. 시험은 모달 내부 초기 포커스를 확인하고 명시적으로 EDIT를 선택한 뒤, Escape와 적용 단추의 Space를 대조하도록 수정했다. 제품 코드와 기본 단추는 바뀌지 않았다. 원시 기록은 `build/n020-style-modal/Modal-run.log`, `Modal-exit.log`, `initial-focus.log`, `enter-default.log`에 있다.

## 정규 262 모달 소유와 포커스 재검수

139차 봉인 앱의 다섯 표적을 폐기 프로필에서 직렬 실행했다. 첫 실행에서 격리 데스크톱 접근 `0x80070005`가 발생해 모달에 도달하지 않았다. 승인된 격리 실행에서 다섯 표적이 각각 실제 1건, 종료 0으로 통과했다.

- 스타일은 양형식의 실제 소유 모달에만 키가 들어가고 탭·업무 변경 뒤 적용을 거절하는 것을 확인했다.
- 표 삽입과 선택 읽기는 대화상자 취소·닫기 뒤 포커스, 캐럿·탭과 원본 및 기존 이력을 대조했다.
- 본문 각주와 미주는 양형식에서 취소·적용 후 소유 창과 본문 캐럿이 돌아오고 저장·재열기와 Undo가 맞는지 확인했다.

봉인 EXE SHA-256 `a0de9ae1fcee0d93977dba5b765c785c3861edfa6601e1ad664abd43223d5340`, 승인 결과 `f9f83449dee59c52fe1bd61489ae8f755efaba0201cbe86012da5486d2d6957f`. 원시 `build/nr26/preserved-batch139-n020`.
