# NR-23 N039 · 두 줄 기록의 재생 서식 경계

기준은 `c214161ae2746bd8dff1db5bc6afb86319ead722`다. 독립 저장 파일 v1은 원문, 두 줄, 파일 형식, 문단 스타일의 두 이름과 방향을 저장한다. 글자 모양과 문단 모양 자체에 대한 기록 당시 증거는 저장하지 않는다. 현재 문서의 서식 증거로 두 줄 붙여넣기의 사전·사후 일치를 확인할 수 있지만, 그 증거로 기록 당시 서식과의 일치 여부를 판정할 수는 없다.

합성 HWP와 HWPX에서 한 문단의 마지막 글자만 굵게 바꾸고 각 문서를 같은 형식으로 저장해 다시 열었다. 다른 문자 모양 증거를 가진 두 승인 후보가 정확히 같은 v1 레코드를 생성했다. 따라서 v1 기록에서 서식 일치를 요구하는 실제 실행은 안전하게 연결할 수 없다. 기존 저장·검토 UI와 v1–12 파일을 유지했고 새 재생 UI는 보류했다.

후속 형식은 현재의 문서 로컬 ID를 영속화하지 않고 문단 모양과 글자 모양 정의의 비교 가능한 증거를 기록해야 한다. v1은 계속 열 수 있어야 하며 동일 서식이 필수인 재생에는 새로 기록한 증거가 필요하다. 새 저장 형식은 이 변경에 포함하지 않았다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-replay-audit'
& "$out/lib-tests.exe" final_two_line_v1_cannot_distinguish_original_character_format --test-threads=1
& build/rhwp-wrap/nr23-n039-macro-ui/editor.exe native_final_two_line_macro_library_records_atomically --include-ignored --test-threads=1
& build/rhwp-wrap/nr23-n039-macro-ui/editor.exe native_macro_v1_preview_cancel_approve_and_reopen_both_formats --include-ignored --test-threads=1
& build/rhwp-wrap/nr23-n039-paste-guard/wrap-tests.exe final_two_line_paste_preserves_direction_style_and_existing_characters --test-threads=1
~~~

현 기준 앱 라이브러리 시험 1건과 이전 캐시 회귀 3건이 통과했다. 가용 메모리가 2GiB 아래인 동안 새 링크를 대기했고, 5,108,756 KiB에서 현 기준 라이브러리 시험을 시작했다. 이전 Win32 표적은 기록 취소·게시 실패·동일 바이트 파일 교체·재열기 및 기존 v1 동작을 검사한다. 일반 bin의 신규 링크와 새 재생 종단 간은 실행하지 않았다. 로그는 위 경로의 `memory.log`, `build.log`, `run.log`에 있다.
