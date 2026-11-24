# N006 확인 중 동일 바이트 원본 교체

기준 47baa048. 격리 HWND에서 합성 HWP와 HWPX의 한 단계 중첩 셀을 선택하고 메뉴 1797을 실행했다. 입력 창에 한글 단어 가쪽을 입력하고 확인창이 열린 동안 원래 파일을 다른 경로로 옮긴 뒤 미리 복사한 동일 바이트의 새 파일을 원래 경로로 옮겼다. 확인을 눌러도 리비전과 셀이 바뀌지 않았고 bound source 조회와 앱 저장 서비스는 ExternalChange를 반환했다. 교체 파일과 옮긴 원본의 바이트를 비교하고 교체 파일 재열기 후 같은 주소의 왼쪽 셀 문구를 확인했다. 정상 승인에서는 한글 가쪽, 같은 부모 list와 자식 주소, 사본 재열기 및 Undo 복원이 유지됐다. 편집 구현과 문자 허용 범위는 기존 상태를 유지했다.

공식 255패치 준비 엔진 14adbbf83c779371 기존 캐시와 Windows GNU Rust 1.93.1로 build/rhwp-wrap/g098/build-n006-source-replacement.ps1 실행. 폐기 프로필에서 n006-source-replacement.exe native_n006_nested_cell_read n006_approved_word --test-threads=1 --nocapture 2건 통과(n006-source-replacement-final.log). 저장 거절은 실제 확인 모달 이후 앱 저장 서비스에서 검증했다. 저장 메뉴 오류 대화상자, 물리 두벌식과 한컴 2024는 미실행이다.
