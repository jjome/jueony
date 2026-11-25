# NR-16 Windows 최초 일반 저장 연결

기준 `92d373b8`. 신규 미바인딩 문서의 일반 저장이 기존 작업 폴더 최초 저장 API를 사용한다. 작업 폴더가 설정된 경우 API가 대화상자 반환 뒤 업무 활성화 세대와 지정 루트의 저장 위치를 검사하고 쓰기가 완료될 때까지 가드를 유지한다. 그 안에서 창은 활성 탭, 문서 버전, 미바인딩 상태를 재확인하고 기존 문서 세션으로 저장한다. 작업 폴더 미설정 시 API의 기존 일반 대화상자 경로를 사용한다. 바인딩 문서의 일반 저장과 다른 이름 저장은 기존 흐름을 유지한다.

Windows GNU `cargo check --release --all-targets --features native-isolated-desktop-tests,model-loopback-tests --offline --locked --jobs 1` 종료 0. 새 창 시험은 합성 HWP/HWPX 각각의 취소, 활성 탭과 버전 유지, 활성 업무 루트에서의 저장 및 재열기를 검사한다. 대화상자 중 업무 변경과 이동한 루트는 기존 API 시험이 검사한다. 현 브랜치에서는 컴파일 경합 때문에 실제 격리 시험은 미실행이다. 로그는 `build/rhwp-wrap/nr16-first-save/check.log`에 있다.
