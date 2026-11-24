# NR-10 G114 인라인 PNG 잘라내기와 원본 보존

기준 `f7568482`, 브랜치 `codex/jueony-02-g114-cut`. Ctrl+X와 편집 메뉴는 같은 경로를 사용한다. 지원 대상은 일반 본문 문단 끝에 직접 배치된 잠금·크기 보호·캡션 없는 정적 PNG 하나다. 같은 문단의 다른 본문 개체, 문단 중간 그림, 외부 그림, 표 블록, 도형·수식·글상자, 중첩·특수 스토리와 혼합 다중 선택의 개체 잘라내기는 지원하지 않는다. 지원하지 않는 개체에 텍스트 잘라내기를 대신 적용하지 않는다.

현재 탭의 문서 버전, 쪽·선택·그림 주소와 편집 가능한 문단을 확인해 PNG를 읽는다. Windows의 등록 `PNG` 포맷에 저장한 뒤 같은 잠금 범위에서 핸들과 PNG 바이트를 다시 확인한다. 전송 실패 또는 미확인이면 문서를 편집하지 않는다. Windows가 이미 기존 클립보드를 비운 뒤의 실패는 시스템 클립보드를 복구할 수 없다.

확인 뒤 같은 버전·주소·PNG 바이트일 때만 기존 wrapper 경계에서 원자적으로 삭제한다. 대상 컨트롤·문자 수를 제외한 저장 모델, 다른 구역과 리소스가 일치하는지 대조한다. 불일치는 엔진 스냅샷으로 복구한다. 성공은 단일 Undo 기록이며 그림 직전 본문 캐럿으로 돌아간다. PNG 리소스는 보존한다. 같은 앱의 PNG 클립보드 붙여넣기는 추가하지 않았다.

## Windows 검증

GNU Rust 1.93.1 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 기준의 254개 패치와 준비 매니페스트의 이름·SHA-256이 일치했다. 전용 출력·임시 프로필 경로는 `build/rhwp-wrap/g114-cut`이다. 사용자의 현재 데스크톱, 클립보드와 프로필은 검증에 쓰지 않았다.

```powershell
editor.exe native_inline_png_cut native_selected_png_resize_modal native_selected_png_placement_modal 'clipboard::tests::' html_clipboard native_paste_rejection_preserves --test-threads=1 --nocapture
git diff --check
```

합성 Ctrl+X에서 HWP/HWPX의 클립보드 잠김·전송 미확인, 지원 밖 인라인 위치를 검사했다. 실패 때 그림 선택, 양쪽 그림, 리비전, Undo 및 입력 SHA-256을 유지했다. 확인 성공에서 해당 그림만 한 번 지우고 Unicode 본문과 이웃 그림을 같은 형식으로 재열었다. 중복 Ctrl+X는 두 번째 게시·삭제를 만들지 않았다. Undo는 편집 전 직렬화 바이트를 복원했고 Redo도 통과했다. 로컬 HGLOBAL 검사는 같은 핸들·바이트만 성공시키고 대체 핸들, 다른 바이트, 짧은 버퍼를 거절했다. 그 밖에 기존 PNG 크기·배치 및 HTML/텍스트 경로를 확인했다.

최종 표적 **15건 통과**, 실패 0건. `build.ps1`·`relink.ps1`에 컴파일 옵션을, `build.log`·`relink.log`·`win32-final.log`에 결과를 기록했다. `git diff --check` 통과.

물리 클립보드 왕복은 이전 전용 스테이션 생성의 `CreateWindowStationW: 0x80070005 (ACCESS_DENIED)` 이후 미실행이다. 실제 OS 게시·readback 및 타 앱 붙여넣기에는 독립 클립보드 권한을 받은 Windows 스테이션이 필요하다.
