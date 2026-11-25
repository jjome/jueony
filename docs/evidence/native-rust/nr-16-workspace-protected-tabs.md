# NR-16 업무 수정 금지 표시

기준 `38e29cd1`. 탭 목록과 현재 상태줄은 파일의 정규 경로 소유 업무와 기존 파일 및 조상 폴더 보호 판정을 사용한다. 선택 업무가 바뀌어도 원본 경로 소유권은 그대로다. 업무 관리 창 복귀, 창 포커스 복귀, 문서 및 탭 상태 갱신 때 표시를 다시 계산한다. UI 조회는 보호 정책 디렉터리나 쓰기 가드를 생성하지 않는다. 정책을 판독할 수 없을 때는 탭과 상태줄에 보호 상태 확인 불가를 표시한다. 소유 업무나 정책 디렉터리가 없는 정상 파일과 잠금이 해제된 파일의 표시는 기존과 같다.

격리 Win32 합성 시험은 두 업무의 HWP/HWPX 탭, 잠금·해제, 업무 변경과 활성 탭 전환 후 현재 읽기 전용 상태를 검사한다. Windows GNU `cargo check --release --all-targets --features native-isolated-desktop-tests,model-loopback-tests --offline --locked --jobs 1` 종료 0. 실제 Win32 하니스 링크·실행은 다른 빌드와 겹치지 않도록 이번에 수행하지 않았다. 로그는 `build/rhwp-wrap/nr16-protected-tab/check.log`에 있다.

후속 후보는 main `dd061b74`의 좌측 패널과 양쪽 갱신 호출을 결합했고, `d21f982b`까지 추가 앱 변경에 대상 파일 중첩이 없음을 확인했다. 작은 합성 표적은 정책 미생성, 잠금, 해제, 손상 및 소유 업무 밖 파일을 포함한다. 최종 Windows GNU 격리 기능 전체 타깃의 타입 검사 종료 0. `build/rhwp-wrap/nr16-protection-unavailable/final-check.log`에 기록했다. 대형 링크와 실제 실행은 통합 순번에 남겼다.
