# NR-23 N039 · 마지막 일반 문단의 두 줄 붙여넣기 경계

기준은 `15567e335c73e1a2179bea905f0642fc5c5962f9`다. 본문 마지막 일반 문단 끝에 두 줄을 붙이는 Win32 편집 경로는 구조적 `paste_body`를 사용한다. 삽입에는 같은 문단 끝에 붙는 첫 줄과 새 문단에 놓이는 둘째 줄이 포함된다. 하나의 편집 이력으로 처리한다.

현재 명시 녹화의 스키마 1 선택 치환은 단일 문단 바이트 범위를 사용한다. 템플릿이 제어 문자를 거절하고, 직접 `record_replace`도 줄바꿈을 포함하면 기존 단일 범위 편집 포트에서 거절한다. 실패했을 때 기록, 이전 문단 원문, Undo 이력은 그대로다. 구조 편집을 나타낼 저장 명령과 각 문단·서식 경계의 승인 지문을 별도로 설계하기 전까지 이 동작은 명시 녹화 후보에서 보류한다. 제품과 스키마에는 변경이 없다.

## 재현

공식 준비 엔진 `14adbbf83c779371`의 255개 패치와 Windows GNU 캐시로 표적 바이너리만 빌드한다. 작업 트리의 임시 프로필과 합성 HWP·HWPX를 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-final-paste'
& "$out/editor.exe" native_final_paragraph_two_line_paste_is_not_a_single_range_recording --include-ignored --test-threads=1
& "$out/editor.exe" native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats --include-ignored --test-threads=1
~~~

첫 표적은 격리 Win32 창의 붙여넣기 핸들러에 합성 클립보드를 공급한다. 원본과 별도 같은 형식 사본을 사용하며, 이전 문단과 기존 글자 굵기, 두 줄의 경계, 한 번 Undo, 원본 바이트를 검사한다. 마지막 문단 뒤에는 기존 내용이 없으므로 뒤에 따르는 기존 문단의 보존은 역방향 선택 붙여넣기 회귀에서 확인한다.

공식 엔진 캐시의 격리 Win32 표적 두 개가 통과했다. Undo 직후 캐럿은 이전 문단에 있을 수 있어, 복구 내용은 별도 사본을 저장하고 문단 주소에서 읽어 확인했다. 로그는 `build/rhwp-wrap/nr23-n039-final-paste/target-only.log`와 `final.log`다. 전체 Cargo 빌드는 실행하지 않았다.
