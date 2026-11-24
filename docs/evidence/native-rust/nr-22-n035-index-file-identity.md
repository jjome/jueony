# NR-22 N035 · 선택 자료의 파일 ID와 색인 버전

기준은 e1215f1b72e100fa6677de0ab4aef1b80f7cea6d다. 한 업무에서 HWP와 HWPX를 선택하고 다른 HWP를 미선택 상태로 둔다. 선택 HWP를 같은 바이트의 별도 파일로 바꿔 SHA-256은 같고 파일 ID만 바뀌는 경우를 재현했다. 재검색은 선택 경로 두 개만 읽었다. 자료 ID와 주변 HWPX 인용은 유지했고 바뀐 파일의 인용 세대가 갱신됐다. 종전 인용은 미리보기·색인 읽기·원본 바인딩에서 거절됐다. 이어지는 원문 변경, 삭제·손상·복구와 별도 공유 잠금·업무 전환 검사도 통과했다.

공식 준비 엔진 14adbbf83c779371의 패치 255개와 오프라인 엔진 캐시 SHA-256을 대조했다. Windows GNU Rust 1.93.1에서 현재 검색·승인 모듈을 4d812edf의 기존 고정 엔진 라이브러리와 연결했다. 관련 색인·질문 순위·연결 파일 저장소 소스에 차이가 없었다. 캐시 이후의 무관한 래퍼·스타일 변경은 이번 표적에 포함되지 않았다.

    build/nr22-n035-index-coherence/n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

10건 통과. 로그 build/nr22-n035-index-coherence/test.log · SHA-256 F948D2C5615113CB1849100F2C6181F4F7B20967E11D31362CBCD5C62AA41E6D.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_native_refresh_withdraws_and_restores_in_selection_order -- --test-threads=1 --nocapture

제품 변경 없이 회귀와 근거를 추가했다. 앱 전체 빌드, 영속 캐시 갱신, 자동 감시, 외부 모델 호출은 범위 밖이다.
