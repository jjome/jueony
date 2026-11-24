# NR-22 N035 · Win32 수동 새로고침 후 이전 인용 철회

기준은 87e666c8e7d408fb15c926f63af4493b3aa39da8이다. 기존 검색창 테스트에서 실제 Win32 컨트롤과 REFRESH 명령 처리기를 사용해 합성 HWP와 HWPX를 각각 선택했다. 파일 ID와 자료 ID를 유지한 채 원문을 바꿔 SHA-256이 달라진 것을 대조했다. 갱신 직후 이전 인용, 선택 버튼 및 미리보기가 사라졌고 새 결과를 고르면 바뀐 본문이 표시됐다.

공유 잠금과 삭제를 각각 재현했다. 새로고침 후 읽기 불가 표시와 빈 결과를 확인했고 이전 인용은 모두 거절됐다. 잠금을 풀면 새 인용을 발급했다. 다른 업무로 전환한 뒤 새로고침하면 결과를 만들지 않고 범위 오류를 보였다. 변경은 회귀 검사와 근거에 한정했다.

Windows GNU Rust 1.93.1에서 공식 준비 엔진 14adbbf83c779371의 패치 255개와 기존 엔진 캐시 SHA-256을 대조했다. 현재 래퍼·라이브러리와 검색창 하니스만 오프라인으로 빌드했다. 하니스의 클립보드 경계는 시험 범위 밖이다.

    build/nr22-n035-manual-win32/n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

10건 통과. 로그 build/nr22-n035-manual-win32/test.log · SHA-256 57E1059BE54A295D0FDDD17AAFF795477C92AE2DB848B020994B3E6518E511AA.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_original_button_keeps_the_selected_body_and_rejects_path_replacement -- --test-threads=1 --nocapture

전체 앱 빌드, 실제 버튼 클릭, 자동 탐색과 외부 호출은 실행하지 않았다.
