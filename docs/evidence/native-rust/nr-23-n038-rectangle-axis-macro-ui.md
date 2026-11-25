# NR-23 N038 · MacroLibrary 사각형 한 축 기록과 재생

기준은 `dc2b3a9f512948c46929a4a3f8d9adc0598602ec`다. 기존 업무 정의 목록의 버튼으로 현재 보이는 직접 사각형의 너비 또는 높이 중 하나를 입력한다. P 속성창이 쓰는 단일 줄 입력과 기존 전후 비교 대화상자를 사용한다. 기록과 재생은 모두 별도로 승인한다. 검토 창은 업무, 기록 이름, 원본 파일과 변경 전후 축 값을 보여 준다.

승인 뒤 업무 리비전, 문서 탭·형식·파일 바인딩, 가시 사각형 및 선택한 업무 정의와 기록을 다시 확인한다. 크기 수정은 기존 B178 setter와 같은 소유자 검사를 사용한다. 기록은 기존 G088 게시 안에서 저장하며 실패하면 편집을 원복한다. 기존 P 명령, 저장 스키마와 전역 메뉴 ID는 그대로다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-rectangle-ui'
& "$out/build.ps1"
& "$out/editor.exe" native_rectangle_axis_macro_records_and_replays_both_formats --include-ignored --test-threads=1
& "$out/editor.exe" native_basic_rectangle_paints_owner_bounds_in_both_formats --include-ignored --test-threads=1
~~~

공식 256패치 GNU 캐시를 사용한다. 첫 표적은 폐기 프로필에서 HWP 너비와 HWPX 높이를 검토한다. 기록 및 재생 취소, Windows 공유 제한에 의한 게시 실패, 같은 형식 사본 재열기, 반대 축·위치·채움·선·소유자와 원본 바이트, 단일 Undo를 대조한다. 둘째 표적은 일반 P 동작을 대조한다. 로그는 위 경로에 있다.

두 Win32 표적이 통과했다. 전용 하니스는 업무 목록·입력·검토 모달을 실제로 구동하고, 일반 P 표적은 전용 자식 프로세스에서 픽셀·마우스 소유자·양축 크기 및 취소를 확인했다. MacroLibrary 표적의 초기 사각형 선택은 기존 Preview 적중 경로를 호출했다. 링크 전 가용 메모리는 4,351,032 KiB였다.
