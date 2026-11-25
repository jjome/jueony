# NR-23 N039 · MacroLibrary의 v2 두 줄 재생

기준은 `d31badc1dc4b18756b04ff208b30105a89ffd842`다. 기존 MacroLibrary에 업무별 두 줄 기록을 함께 표시한다. 읽을 수 있는 v1 항목은 서식 증거가 없어 재기록이 필요하다고 표시하고 실행을 비활성화한다. v2는 현재 1구역 마지막 일반 본문 끝의 원문·문단 스타일명·방향·해석된 서식 지문·파일 형식이 일치해야 전후 검토에 들어간다.

승인 시 현재 업무·탭·리비전·캐럿과 파일 바인딩을 다시 확인한다. G088 편집 검증 후 같은 업무 잠금에서 선택한 이름과 기록 전체를 다시 읽어 비교한다. 삭제·손상·변경·잠금 경합은 승인 작업을 원복하며 재생은 기록 파일에 쓰지 않는다. 전역 메뉴 번호, AI 레지스트리와 기존 한 줄 기록 파일은 변경하지 않았다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-replay-ui'
& "$out/build.ps1"
& "$out/editor.exe" native_final_two_line_macro_library_records_atomically --include-ignored --test-threads=1
& "$out/editor.exe" native_macro_v1_preview_cancel_approve_and_reopen_both_formats --include-ignored --test-threads=1
& "$out/normal-bin.ps1"
& build/rhwp-wrap/nr23-n039-v2/wrap-tests.exe final_two_line_paste_preserves_direction_style_and_existing_characters --test-threads=1
& build/rhwp-wrap/nr23-n039-v2/lib-tests.exe final_two_line_store_shares_gate_and_preserves_legacy_on_failure --test-threads=1
~~~

합성 HWP·HWPX에서 기존 기록/승인 창을 폐기용 프로필로 구동한다. 같은 바이트 외부 파일 교체, v1 차단, 굵기 불일치, 취소, 승인 중 기록 손상, 실제 게시 실패 원복, 성공 후 같은 형식 재열기와 Undo 한 번을 검사한다. 독립 캐시 표적은 동일 정의의 다른 모양 ID 및 업무별 잠금·격리를 검사한다. 정규 실행 파일은 테스트 기능과 테스트 하니스 없이 Windows GNU로 링크한다. 검증 로그는 위 무시 경로에 있다.

Win32 2건과 기존 래퍼·저장 표적 각 1건이 통과했다. 정규 Windows GNU 실행 파일은 rustc로 링크했고 크기는 70,494,720바이트다. Cargo 전체 빌드와 정규 실행 파일의 별도 프로세스 UI 조작은 수행하지 않았다.
