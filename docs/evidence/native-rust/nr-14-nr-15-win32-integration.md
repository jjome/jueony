# 상속 머리말·꼬리말과 표 캡션 Win32 통합

기준은 `f71f6bae3e2a8f7ab5c6d71443886e1aa2f509c1`이다. 별도 로컬 브랜치 `codex/win32-story-caption-f71f6bae`에 다음 병합점을 만들었다.

| 병합 | 고정 SHA |
| --- | --- |
| 상속 머리말·꼬리말 후보 `33386913` | `b623d548967fc5fe22c2023cfff7b2d58c96a1d5` |
| 표 캡션 후보 `0245a6f4` | `e56baad4a1ab05f96799086f059459a73be9f880` |

공용 한 줄 모달은 현 main의 탭 간격 편집 호출을 계속 받는다. 상속 머리말·꼬리말은 쪽의 실제 원본 선언을, 캡션은 선택한 본문 직속 표 주소와 마지막 캡션 문단을 사용한다. 충돌 해결에서 탭 메뉴와 캡션 메뉴, 셀 검색 모듈과 캡션 편집 캡처, 원본 선언 안내와 캡션 모달 진입점을 함께 유지했다.

## 재현

Windows GNU Rust 1.93.1과 기존 LLVM MinGW 및 준비된 고정 rhwp를 사용한다. 동일한 테스트 바이너리에서 두 검사를 순차 실행한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/notes-target --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests --no-run
# 테스트 실행 권한이 있는 Windows 세션에서 Cargo가 출력한 바이너리를 실행
& $testExecutable inherited_story_edits_restore_win32_body_focus_in_both_formats --nocapture --test-threads=1
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& $testExecutable native_selected_table_caption_modal_recovers_both_formats --nocapture --test-threads=1
```

실제 한글 앱 **NOT_RUN**.

## 순차 실행 결과

1. 상속 머리말·꼬리말 표적 1개가 HWP·HWPX 4개 조합을 통과했다. 둘째 구역의 캐럿·선택과 본문 HWND 포커스를 유지하면서 첫 구역 원본 선언을 편집했다. 두 형식의 저장·재열기로 두 쪽의 동일 소유자, 두 구역 본문 및 이웃 선언을 확인했다. 메뉴 Undo 한 번으로 원래 텍스트를 복원했다. 로그는 `build/rhwp-wrap/notes-target/win32-combo-f71f6bae-stories.log`이고 SHA-256은 `1302f29f2d7925eb6aacc501bb312f63e7c4d6e3fd1c47b09a78eb1ca49c2b18`다.
2. 표 캡션 표적 1개가 HWP·HWPX 두 조합을 통과했다. 취소와 선택·탭 변경 거절, 선택한 직속 표의 마지막 캡션 문단 편집, 승인 후 셀 캐럿·선택과 HWND 포커스 반환을 확인했다. 저장·재열기 후 정확한 표 제어 주소와 다른 표를 대조했다. 메뉴 Undo 한 번으로 기준 직렬화 바이트를 복원했다. 로그는 `build/rhwp-wrap/notes-target/win32-combo-f71f6bae-caption.log`이고 SHA-256은 `1f29cfd0ea77b5da1f0845b4636a8e0dcbc159578c0585116acb10572b0bb738`다.

빌드 로그는 `build/rhwp-wrap/notes-target/win32-combo-f71f6bae-build.log`다. 캡션 검사의 전용 자식 프로세스는 데스크톱 핸들을 자식 종료까지 유지하고 정상 종료했다.
