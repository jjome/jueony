# NR-23/N040 양식 사본의 늦은 승인

기준은 `d436c6ad5`다. 업무 목록은 처음 열린 업무 리비전을 이미 기억했다. 양식 사본은 저장 대화상자 뒤에 그 업무를 확인했고, 별도 `ApprovedForm`은 원본 파일 신원을 확인했다. 하지만 양식 선택이 끝난 뒤에 편집기 원본을 처음 캡처했고, 양식 검토가 열린 동안 활성 탭 또는 문서 리비전이 바뀌어도 기존 사본을 저장할 수 있었다. 디스크의 이전 원본이 그대로인 탭 전환은 파일 바인딩만으로 판별되지 않는다.

양식 사본 진입점에서 목록이 열릴 때의 탭과 문서 버전을 사용한다. 변수를 받은 뒤와 검토·저장 대화상자를 지난 뒤에 같은 업무 리비전과 정의 및 같은 탭·문서를 요구한다. 검토용 원본의 현재 파일 바인딩, 경로·내용 지문·형식과 저장되지 않은 편집도 다시 확인한다. 양식 사본의 독점 파일 생성 및 파일 계층 원본 신원 검사는 기존 포트를 사용한다.

확장한 HWND 회귀는 합성 양식 SYN-N040-001에서 목록 선택 중과 검토 중 탭 전환, 검토 중 동일 바이트 파일 교체와 업무 전환을 주입한다. 각각 저장 대화상자 진입 거절과 대상 파일 부재를 확인하도록 구성했다. 기존 케이스에는 정상 HWP/HWPX 사본, 원본 및 기존 출력 보존, 취소, 동일 형식 재열기와 반복 실행이 포함된다.

예정된 HWND 필터는 `--exact window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths --include-ignored --test-threads=1 --nocapture`다. 이번 후보에서는 GUI 링크 또는 HWND 런타임을 실행하지 않았다.

## 실행 근거

Windows GNU Rust 1.93.1과 고정 엔진 2d33cc40da36477e(256패치)의 기존 오프라인 캐시를 재사용했다. 기존 BusinessForm 파일 표적을 별도 소형 실행 파일에 연결하고, 동일 바이트로 원본 파일을 교체한 추가 사례를 포함해 HWP/HWPX에서 실행했다. `n040-late-approval-probe.exe --exact nr23_file_template_requires_approval_and_protects_the_bound_source_and_destination --nocapture`는 1건 통과했다. 정상 사본의 재열기, 기존 대상 보존, 원본 교체·내용 변경 거절과 출력 파일 부재를 확인했다.

로그 디렉터리는 격리 작업트리의 `build/rhwp-wrap/nr23-g088-columns/`이다. 파일 표적 로그는 `n040-late-approval-probe.log`다.
Win32 전체 테스트 크레이트의 링크 없는 `--test --emit=metadata` 검사도 종료 코드 0으로 통과했다. 로그는 `n040-late-approval-win32-type-final.log`다. 소형 파일 표적 실행 파일의 SHA-256은 `c36984184ab67f6e5f28c30128768214cc21b70775820c4291a93e633bd2027b`다.
