# NR-26 1ce4aea3 Windows Excel 인용·A016 타입 검사

고정 제품 1ce4aea3b1562d5de25fce6967f317e734aee394, 트리 c74d6890c5592b3d7ef3418bc67f2b534c6e2152. 분리 아카이브 SHA-256 48de5707fb69184057dc9fada51d408f1a78f63db56ea33c4a42edf9f7b7ea2b. 준비 엔진 2d33cc40da36477e의 256개 패치와 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539를 대조했다. Windows GNU Rust/Cargo 1.93.1과 기존 전용 오프라인 캐시를 사용했다.

고정 앱 매니페스트에서 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu를 순차 실행했다.

| 추가 인자 | 종료 | 원시 로그 SHA-256 |
| --- | --- | --- |
| --all-targets | 0 | a1719526f35e927204452a23514039b7be2789f6b4578963f1a445ed75e7ade5 |
| --test native_r10_context_boundary | 0 | d14a97040d01df3bffd808c2e7304b2fed2f93ee483413e33a8c3cb69ac1bae |
| --all-targets --features native-isolated-desktop-tests,model-loopback-tests | 0 | 7e7ce43113c993c5911ad93413e21bf41afd97242a16db838cc1a6def9be0360 |

기본 R10 구성은 Excel 인용 편집 승인과 적용 시점의 Git 기록을 다루는 approved_excel_citation_edit_records_git_only_on_apply를 컴파일했다. 앱 테스트 타깃에는 A016 문단 배경 승인 및 왕복 하니스가 포함됐다. 컴파일러 경고는 남았다. 실행 회귀, 앱 링크와 설치는 미실행이다. 제품 소스 및 공용 main·진행표·원격을 수정하지 않았다.

build/task17/1ce4aea3/run-with-local-cache.ps1에 check, check-r10, check-isolated 모드를 전달해 재현한다. 원시 로그와 명령·결과 JSON은 각각 check-1b7bda53-27a6-4734-8c8a-08c82c9c04dd, check-r10-9be5ae09-0890-4c76-b0b3-bae239c89546, check-isolated-d5e4e363-e2bf-4aaa-8259-637ab76cc7d0에 있다.
