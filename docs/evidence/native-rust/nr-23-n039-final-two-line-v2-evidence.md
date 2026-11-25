# NR-23 N039 · 두 줄 기록 v2의 서식 증거

기준은 `f23ddfe0d38599a3dad459c745d29708feb705ac`다. 새 두 줄 기록에 SHA-256 서식 증거 한 필드를 추가했다. 일반 기록 화면에서 생성한 v2는 문단 모양과 기존 문자별 글자 모양을 비교할 수 있다. 모양 ID는 영속화하지 않는다. 탭·글꼴·테두리 참조를 정의로 해석하고 원시 보존 바이트와 문서 로컬 ID를 제거한 뒤 다이제스트를 계산한다. 임베디드 글꼴, 이미지 테두리 채움, 번호 머리 모양 또는 해석되지 않는 참조는 지원 범위에서 제외한다. 파일 경로와 ID는 여전히 활성 승인에만 사용한다.

같은 형식의 폐기 사본과 활성 결과가 같은 문단 모양·기존 글자 모양 증거를 만족해야 한다. 기존 글자 모양 ID와 새 글자의 마지막 글자 모양 상속 검증도 유지한다. 새 서비스 검사는 원문·줄·문단 스타일 이름·방향·형식과 지문이 모두 일치해야 통과한다.

독립 파일의 v1과 v2를 읽고 기존 레코드를 보존한다. 첫 v2 기록을 게시할 때 독립 파일의 헤더만 v2로 올라가며 기존 v1 레코드에는 증거가 비어 있다. 기존 `recordings.json` v1–12, 한 줄 UI와 기존 내보내기는 변경하지 않았다. 새 v2를 모르는 구버전은 업그레이드된 독립 두 줄 파일을 열 수 있다거나 자동 변환한다고 가정하지 않는다. 두 줄 재생 UI는 연결하지 않았다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-v2'
& "$out/build.ps1"
& "$out/wrapper.ps1"
& "$out/app.ps1"
& "$out/editor.exe" native_final_two_line_macro_library_records_atomically --include-ignored --test-threads=1
& "$out/editor.exe" native_macro_v1_preview_cancel_approve_and_reopen_both_formats --include-ignored --test-threads=1
& "$out/wrap-tests.exe" paragraph_direction_tests --test-threads=1
& "$out/lib-tests.exe" final_two_line_v1_cannot_distinguish_original_character_format --test-threads=1
& "$out/lib-tests.exe" final_two_line_local_approval_is_atomic_in_both_formats --test-threads=1
& "$out/lib-tests.exe" macro_store::tests --test-threads=1
~~~

Windows GNU 오프라인 캐시를 사용했다. 합성 HWP·HWPX에서 모양 정의가 같고 ID만 다르면 같은 지문이었다. 실제 Win32 표적은 v2 기록과 문서 사본을 재열었으며, 기존 v1 목록의 검토·승인 동작도 대조했다. 빌드와 실행 로그는 위 무시 디렉터리에 있다.

Win32 2건, 래퍼 2건, 승인 서비스 2건, 저장 회귀 15건 통과. Windows junction 권한이 필요한 시험 1건은 제외했다. 가용 메모리를 각 컴파일 직전에 확인했으며 최저 기록은 3,219,624 KiB다.
