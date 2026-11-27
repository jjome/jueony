# NR-18 N016 검증된 보기 원본 세대

기준 6cf9c673b. 새 Windows Jueony::verified_view_source는 현재 문서 버전의 bound source를 기존 view_source/read_bound로 실제 재검증한 뒤 같은 검증 기준의 기존 history_stamp를 opaque ViewSourceGeneration으로 반환한다. 기존 stamp는 볼륨 일련번호, 128비트 Win32 파일 ID, 저장 바이트 SHA256을 해싱한다. 파일 ID를 원시값으로 노출하거나 별도 조회 경로를 만들지 않았다. 반환된 증표는 디스크 원본에 관한 것이므로 호출부에서 미저장 모델·정확 표시 소유자·문서/업무/쪽을 여전히 검증해야 한다.

공유할 저장 필드는 필요한 scoped record에만 ViewSourceGeneration으로 둔다. 세대 증표가 빠진 기존 v9는 이전 보기 복원 계약으로 계속 읽을 수 있으며, 물리 원본이 필요한 셀 미주 복원의 승인 근거로는 사용하지 않는다. 이번에는 N015 또는 전역 schema/fallback/프로필 파일 소스를 변경하지 않았다. 제품 메뉴·저장·선택 복원은 연결하지 않았다.

전용 build/n016-view-generation/check-file-id.ps1을 새 PowerShell 프로세스에서 실행했다. 합성 HWP/HWPX의 같은 경로·바이트 대체가 각각 다른 Win32 파일 ID를 가졌고 원래 파일을 다시 놓자 양형식 원본 ID와 해시가 정확히 돌아왔다. file-id.log에 두 파일 ID와 SHA256을 기록했다. 이는 OS 경계 실측이며 새 Rust API의 실행 결과로 계산하지 않는다.

정확 앱 회귀는 --test native_view_source_generation의 n016_verified_file_generation_survives_process_restart다. 직렬화한 타입 증표를 새 프로세스에서 읽고 동일 경로/바이트의 다른 파일을 구분하며, 열린 이전 바인딩은 ExternalChange이고 되돌린 원본은 기존 증표와 같은지 단언한다. Windows Rust 구문 검사와 git diff --cached --check 통과. #17 중이라 Cargo·링크·앱 표적의 실제 실행은 보류했다.
