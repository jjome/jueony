# NR-23 N039 · MacroLibrary 두 줄 기록 형식 검토

기준은 `5fc25ea0`이다. 기존 MacroLibrary는 업무별 이름으로 기록을 읽으며 `recordings.json`의 버전은 그 파일 안 모든 명령이 요구하는 최대 스키마다. v1 본문 선택 레시피는 한 문단 범위 교체만 나타낸다. 현 저장 스키마 1–12에는 마지막 문단 분할, 두 줄, 방향·글자 모양 검증을 표현하는 명령이 없다. 기존 본문 기록 handler는 활성 편집을 적용한 뒤 별도로 기록을 저장한다. 이 handler를 두 줄에 재사용하면 G088의 게시 실패 원복을 보장할 수 없다.

## 사용자 진입 및 버전 제안

기존 MacroLibrary 안에 별도 유형을 표시한다. 항목 이름은 “마지막 본문 문단에 두 줄 삽입”으로 하고, 검토 창에 현재 업무, 파일명·형식, 대상 문단과 삽입 전후 두 줄을 보여 준다. 사용자에게 승인 시 편집과 업무 기록이 함께 이루어지고 실행마다 대상 검토가 필요하다고 알린다. 전역 메뉴 ID는 추가하지 않는다.

업무별 `final-two-line-recordings.json`에 독립 버전 1을 제안한다. 기존 저장소의 원자 게시·파일 잠금·경합 정책을 사용한다. 현재 `recordings.json`의 최대 버전을 올리면 구버전에서 기존 모든 기록을 읽을 수 없으므로 두 파일을 따로 둔다. 새 파일에는 명시적인 명령 종류, 각각 비어 있지 않은 두 줄, 대상의 정확한 원문 및 해당 형식에서 안정적으로 검증 가능한 스타일·방향·글자 모양 증거만 저장한다. 편집기·문서 탭·업무·리비전·캐럿, 외부 파일 ID 및 활성 문서 지문은 매 실행 시 현재 세션에서 다시 확인하고 일회성 승인에 묶는다. 영속 기록에 탭이나 로컬 파일 ID를 저장하지 않는다. 로컬 스타일/글자 모양 ID만으로 다른 문서를 비교할 수 없다면 동일 문서에서만 실행을 허용한다.

기록·실행은 1구역 마지막 일반 본문 문단의 끝과 정확한 두 일반 텍스트 줄에 한정한다. 사본 재열기와 활성 검증이 같은 증거를 사용한다. 검토 직전에 연결된 원본 파일을 다시 읽을 때 Windows 파일 ID를 함께 대조한다. 기록 시에는 G088 체크포인트 안에서 활성 결과를 검증하고 독립 저장소에 게시하며, 게시 실패나 사후 검증 오류에서 복원한다. 일반 v1 기록 버튼과 데이터는 기존 경로를 사용한다. 새 저장 유형과 UI는 이 커밋에서 구현하지 않았다.

## 캐시 회귀

가용 메모리 1,543,540 KiB에서 신규 링크 없이 기존 Windows 바이너리를 실행했다. 이전 내부 승인 후보에서 기존 파일 ID 시험, 합성 양형식의 내부 승인·업무/탭/리비전/캐럿 거절, G088 서식 오류 원복, 기존 v1 로드가 각각 통과했다. 이전 Win32 표적에서 v1 검토·취소·승인·양형식 재열기와 일반 두 줄 붙여넣기의 v1 기록 거절이 각각 통과했다. 파일 ID 표적은 같은 바이트의 외부 교체를 HWP/HWPX 확장자에서 저수준으로 재현한다. 새 MacroLibrary 승인 경로의 교체 거절 및 현재 기준의 전체 UI는 미실행이다.

~~~powershell
$lib = 'build/rhwp-wrap/nr23-n039-local-approval/lib-tests.exe'
$ui = 'build/rhwp-wrap/nr23-n039-atomic-paste/editor.exe'
& $lib a_replacement_with_identical_bytes_is_not_the_bound_file --test-threads=1
& $lib final_two_line_local_approval_is_atomic_in_both_formats --test-threads=1
& $lib recorded_edit_rolls_back_post_paste_validation_error --test-threads=1
& $lib r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats --test-threads=1
& $ui native_macro_v1_preview_cancel_approve_and_reopen_both_formats --include-ignored --test-threads=1
& $ui native_final_paragraph_two_line_paste_is_not_a_single_range_recording --include-ignored --test-threads=1
~~~

로그는 `build/rhwp-wrap/nr23-n039-macro-library-audit/run.log`에 있다.
