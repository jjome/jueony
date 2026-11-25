# NR-23 N039 · MacroLibrary 마지막 본문 문단에 두 줄 삽입

기준은 `a7b81141f55beab7a75eb11c9c9d5147ac123ee5`다. 기존 MacroLibrary의 로컬 버튼으로 첫째 줄, 둘째 줄 및 기록 이름을 받아 별도 검토 창에 현재 업무, 파일, 문단과 삽입 전후를 표시한다. 줄은 각각 비어 있지 않은 일반 텍스트이며 마지막 일반 본문 문단의 끝에서만 승인할 수 있다. 승인 시 업무와 현재 문서·캐럿을 다시 확인한다. 연결된 파일 ID·내용과 활성 문서 지문이 일치해야 G088 안에서 편집을 검증하고 MacroStore 독립 스키마 1에 게시한다.

기존 한 줄 치환, 저장 단축키, 전역 메뉴 번호와 기존 내보내기 형식에는 변경이 없다. 두 줄 기록은 기존 정의 내보내기에 포함되지 않는다. 이번 UI는 기록과 활성 적용을 위한 진입점이며 저장된 두 줄 기록의 재생 버튼이나 새 프로세스 재열기 시험은 포함하지 않는다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-macro-ui'
& "$out/build.ps1"
& "$out/editor.exe" native_final_two_line_macro_library_records_atomically --include-ignored --test-threads=1
& "$out/editor.exe" native_macro_v1_preview_cancel_approve_and_reopen_both_formats --include-ignored --test-threads=1
& "$out/editor.exe" native_final_paragraph_two_line_paste_is_not_a_single_range_recording --include-ignored --test-threads=1
~~~

기존 Windows GNU 오프라인 캐시와 폐기용 프로필을 사용한다. 새 하니스는 합성 HWP·HWPX 모두에서 실제 Win32 목록, 입력과 승인 창을 구동한다. 취소, 같은 바이트의 외부 파일 교체, Windows 공유 삭제 권한으로 막은 기록 게시, 성공 후 독립 파일에서의 기록 재로딩과 같은 형식 문서 사본 재열기, 한 번의 Undo 및 원본 보존을 대조한다. 단계별 메모리와 결과는 위 경로에 저장한다.

Windows 표적 3건이 모두 통과했다. 각 빌드 시작의 가용 메모리는 4,737,032 KiB, 4,279,328 KiB, 4,330,468 KiB였다.
