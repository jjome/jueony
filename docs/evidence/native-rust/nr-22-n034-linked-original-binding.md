# NR-22 N034 · HWP/HWPX 원본 바인딩

기준은 d82c1f1636730c830cfc631759e42d6b443659d2다. [LinkedOriginal](../../../apps/editor-native/src/workspaces/linked_original.rs)은 선택 시점에 검증된 인용 좌표와 기대 SHA-256을 받아 로컬 원본을 묶는다. Windows 볼륨·파일 ID와 바이트를 같은 읽기 전용 핸들에서 얻는다. 명시적으로 open을 호출하면 프로필, 활성 업무와 리비전, 루트·상대 경로, 파일 ID 및 SHA-256을 확인한 후 바이트·형식·좌표를 반환한다. 호출자는 반환 바이트를 메모리에서 열 수 있다.

합성 HWP·HWPX에서 동명 파일 두 경로와 두 업무, 본문의 중복 숫자와 둘째 문단을 시험했다. 정상 개방은 원본 바이트와 둘째 문단을 반환한다. 불일치 지문, 공유 잠금, 원문 변경, 파일 이동으로 경로가 비는 경우, 본래 파일이 살아 있는 상태에서 같은 바이트를 복사한 별도 파일, 업무 전환 및 복귀 후 이전 토큰을 거절했다.

Windows GNU Rust 1.93.1의 표적 하니스가 현재 workspaces 소스와 고정 통합 캐시의 엔진·문서 API를 사용했다. 하니스 안에서 모델 설정 생성자만 캐시의 공개 API에 맞췄다. WIn32 파일 ID 호출은 실제로 실행했다. 결과는 신규 1건과 기존 연결 폴더 5건 통과다.

- build/nr22-n034-original-binding/test.log · SHA-256 4DEBA271548CC481A583B33A695933E4E4D6AB11B02035CBAA159C38ABCE708E
- build/nr22-n034-original-binding/linked-folders.log · SHA-256 08FF35BBAD63B329397FE9A11DCAFDA873B82445EAD874E6D2E65DD3F5A3CF5D

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib original_open_rechecks_identity_digest_and_scope_in_both_formats -- --test-threads=1

범위는 도메인 바인딩이다. 향후 선택 UI에서 토큰을 발급하고 명시 열기 단추에서 반환 바이트와 좌표를 탭·캐럿에 적용해야 한다. 실제 UI, XLSX와 외부 프로그램은 검증 범위 밖이다. 전송 승인 흐름은 변경하지 않았다.
