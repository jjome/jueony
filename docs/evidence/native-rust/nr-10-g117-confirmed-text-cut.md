# NR-10 G117 Windows 본문·셀 잘라내기의 게시 확인

기준 `e49c0afd`, 전용 ref `codex/jueony-02-g117-cut`. Ctrl+X 및 편집 메뉴의 텍스트 잘라내기는 본문 한 문단 또는 일반 표의 동일한 직접 편집 셀에서 지원한다. 기존 선택 형식과 개체 잘라내기 제한, 문자열 복사와 PNG 잘라내기 확인은 유지한다.

문서 버전과 선택 주소, UTF-8 경계 및 대상 보호를 확인한다. 문서 기본 글자 모양과 그 모양의 굵기 변형만 이 방식의 HTML로 표현한다. 다른 서식, 지원 밖 셀·스토리, 여러 본문 문단·셀 또는 과대한 표현은 게시 전에 거절한다. HTML은 텍스트를 이스케이프하며 제한된 공백 보존 래퍼와 굵기를 사용한다. 생성한 HTML을 기존 디코더로 읽어 Unicode 원문과 굵기 구간이 일치하는지 대조한다.

두 포맷의 HGLOBAL을 먼저 준비하고 한 번 연 Windows 클립보드에 `CF_UNICODETEXT`와 `HTML Format`을 게시한다. 둘 모두 게시한 핸들·바이트가 확인된 뒤 문서 버전·문단·선택 방향·원문을 재확인하고 기존 텍스트 편집 한 건으로 삭제한다. 클립보드 잠김과 부분 게시·readback 실패에서는 원문과 Undo를 유지한다. Windows가 이미 클립보드를 비웠거나 첫 포맷을 게시한 뒤 실패하면 이전 클립보드까지 복구하지는 않는다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1` 및 기존 오프라인 캐시를 사용했다. 준비 매니페스트의 254개 패치 이름과 SHA-256이 일치했다. 전용 빌드와 폐기 프로필은 worktree의 `build/rhwp-wrap/g117`에 있다.

```powershell
editor.exe native_cut_requires_both confirmed_cut_rejects clipboard_commands_keep 'clipboard::tests::' html_clipboard text_cut_markup native_inline_png_cut native_paste_rejection_preserves --test-threads=1 --nocapture
git diff --check
```

최종 표적 **17건 통과**, 실패 0건. 격리 Win32의 HWP/HWPX 본문 굵기 선택과 직접 셀 일반 선택에서 잠김·게시 미확인·지원 밖 서식 때 원본 파일 바이트, 리비전, 역방향 선택과 Undo를 보존했다. 두 표현의 확인 성공에서 한 번 잘라내어 동일 형식으로 재열었고, 단일 Undo로 편집 전 직렬화 바이트를 복원한 뒤 Redo했다. 별도 단위 검사에서 오래된 리비전·이동한 선택, HTML의 공백·보조 평면 문자·굵기와 잘못된 UTF-8 위치를 확인했다. 기존 인라인 PNG 잘라내기와 붙여넣기도 통과했다. `build.log`, `relink-final.log`, `win32-final.log` 및 `git diff --check`를 근거로 남겼다.

실제 Windows 공유 클립보드·타 앱 왕복은 이전의 격리 스테이션 생성 제한 `CreateWindowStationW: 0x80070005 (ACCESS_DENIED)`으로 미실행이다. 이번 검사는 격리 Win32 창의 합성 Ctrl+X와 앱 내부의 합성 게시 결과, 로컬 HGLOBAL만 사용했다. 실제 OS 게시와 타 앱 읽기는 독립 클립보드 권한이 있는 Windows 스테이션에서 검증해야 한다.
