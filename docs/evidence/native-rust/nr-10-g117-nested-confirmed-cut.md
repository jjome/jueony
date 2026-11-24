# NR-10 G117 중첩 셀의 게시 확인 잘라내기

기준 `f12901ef`, 전용 ref `codex/jueony-02-g117-nested`. 활성 쪽의 중첩 표 경로, 셀 행·열 및 문단, UTF-8의 방향 있는 선택과 리비전을 캡처한다. 기존 wrapper의 중첩 셀 resolver로 본문 표부터 마지막 셀까지 확인한다. 보호·병합·필드·잠긴 표·지원 밖 컨트롤, 부모 셀 주소, 잘못된 열이나 문단, 기본 글자 모양과 굵기 외 서식 및 셀 블록·여러 문단 선택은 이 잘라내기의 지원 범위 밖이다.

기존 G117 Unicode/HTML 준비와 두 포맷의 HGLOBAL readback을 사용한다. 두 포맷 게시가 확인된 뒤에도 같은 문서 리비전, 쪽, 중첩 표 경로, 방향 선택, 원문이 일치해야 한다. 기존에 검증된 중첩 셀 범위 삭제를 문단 병합 없이 호출하고, 성공하면 한 단계 Undo를 기록한다. 본문·직접 셀, PNG, HTML 붙여넣기와 일반 중첩 셀 복사·붙여넣기의 지원 범위는 그대로다.

## 검증

Windows GNU Rust 1.93.1과 기존 작업의 준비 엔진·캐시를 사용했다. 출력·프로필은 `build/rhwp-wrap/g117-nested`다.

```powershell
editor.exe native_nested_cut native_cut_requires_both native_word_delete native_nested_caret_and_f5 native_inline_png_cut html_clipboard --test-threads=1 --nocapture
wrapper.exe nested_clipboard_preflight --test-threads=1 --nocapture
git diff --check
```

- `win32.log` 9건 통과. HWP/HWPX에서 실제 HWND에 합성 Ctrl+X를 보내 잠김과 게시 실패 시 역방향 선택·커서·리비전·Undo를 보존했다. 확인 성공은 지정한 중첩 셀의 이모지만 지웠다. 앞뒤 글자와 이웃 문단을 같은 형식 저장·재열기에서 대조하고, Undo의 직렬화 바이트와 입력 파일의 원래 바이트를 확인했다. 부모 주소·없는 열·보조 평면 문자 내부 바이트도 거절했다. 기존 본문/직접 셀 잘라내기, PNG/HTML, 중첩 F5와 단어 삭제가 통과했다.
- `wrapper.log` 1건 통과. 양형식에서 보호 부모 경로 및 기울임을 포함한 서식 범위를 거절했다. 일반 범위와 원문을 대조했다.

실제 Windows 클립보드와 타 앱 왕복은 이전 격리 스테이션의 `CreateWindowStationW: 0x80070005 (ACCESS_DENIED)`로 미실행이다. 실환경 재검증에는 독립 클립보드 권한을 가진 Windows 스테이션이 필요하다. 사용자 프로필·입력 데스크톱과 공유 클립보드는 사용하지 않았다.
