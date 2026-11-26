# NR-22 N037 · 한 번의 인용 검토에 섞인 다른 업무 자료

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`. 기존 업무 전환 검수는 다른 업무의 단건 인용 읽기 거절을 확인했다. 새 Windows 통합 시험은 두 업무의 별도 색인에 이름과 본문이 같은 합성 문서를 두고, 화면상 같은 `47,500원` 발췌 두 건을 한 검토 요청에 섞는다. 다른 업무의 인용을 앞뒤 어느 위치에 넣어도 `WrongWorkspace`로 전체 검토가 거절된다. 정상 대조군은 같은 업무의 한 건을 승인해 전송용 데이터 한 건을 얻는다. 제품 코드 변경, 계정, 외부 호출 및 GUI 실행은 없다.

Windows GNU Rust 1.93.1에서 배포 영수증 `035377f54c8a857992cfcb07060d5c0ed75fd1b6`의 256패치 엔진 `2d33cc40da36477e`로 빌드된 라이브러리 캐시를 읽기 전용 재사용했다. Cargo.lock 해시가 일치하고 참조 색인·전송·업무 저장소는 두 기준 사이 Git 차이가 없었다. 엔진 래퍼의 별도 본문 끝 위치 API 추가는 이 시험에서 사용하지 않는다. 전체 GUI 링크 없이 커밋한 시험 소스를 `rustc --test --emit=metadata`로 타입 검사하고 소형 시험 실행기만 링크했다.

`build/nr22-n037-mixed-review/workspace.exe --nocapture --test-threads=1` 결과 1건 통과, 실패 0건. 로그 `build/nr22-n037-mixed-review/test.log` SHA-256 `9BBA229688BBA54FA742D92BF22FABEC7E7CB36048B386FC38CF5F8F9142F0A3`.

정확 기준으로 재현하려면 준비 엔진·오프라인 캐시가 있는 Windows에서 실행한다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test reference_transfer_workspace -- --test-threads=1
