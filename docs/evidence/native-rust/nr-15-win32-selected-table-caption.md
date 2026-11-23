# NR-15 / B079 선택한 본문 표의 캡션 편집 후보

기준은 `81d2abc5`이며, 배정 브랜치에 병합 커밋 `dad82e22`로 반영했다. 후보는 편집 메뉴의 **표 캡션 마지막 문단 편집** 한 가지다. 기존 셀 선택 좌표에서 본문 직속 표 주소를 얻고 기존 캡션의 마지막 문단을 연다. 쓰기는 앞서 검증한 평문 캡션 경로를 사용한다. 중첩 표는 선택 단계에서 제외된다.

대화상자를 열기 전에 탭, 문서 버전, 소유 표 주소, 캡션 문단 번호와 원문을 캡처한다. 적용 직전 현재 탭·버전·표 주소·원문을 확인한 뒤 UTF-8로 바뀐 범위만 전달한다. 성공하면 동일 페이지를 다시 표시하고 기존 실행 취소 이력을 사용한다. 렌더러와 창 입력 좌표 계산은 기존 경로를 사용한다.

## 재현

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --bin jueony-editor-native selected_table_caption_rejects_approval_after_owner_switch_in_both_formats
git diff --check
```

실제 실행은 [동일한 Windows GNU 캐시](nr-15-picture-selection-resize.md)에 최신 wrapper·editor를 연결해 `rustc --test apps/editor-native/src/main.rs`로 빌드했다. 같은 바이너리의 `document_menu::tests`는 1건 통과, `preview::tests`는 22건 통과·1건 제외였다.

HWP/HWPX 각각에서 두 표가 있는 문서를 열어 실제 페이지 셀 좌표를 기존 포인터 경로에 전달했다. 첫 표의 캡션을 캡처하고 두 번째 표를 선택하자 이전 승인이 거절됐다. 버전, 저장 바이트, 빈 실행 취소 이력이 유지됐다. 첫 표를 다시 선택한 정상 흐름은 같은 형식으로 저장·재열기 후 캡션과 다른 표 주소를 확인했다. Undo 한 번으로 이전 바이트가 복원됐다.

후보는 Win32 메뉴와 대화상자까지 컴파일했다. 실제 HWND 모달 승인, 탭 전환 메시지 주입, 한글 앱 비교는 실행하지 않았다.
