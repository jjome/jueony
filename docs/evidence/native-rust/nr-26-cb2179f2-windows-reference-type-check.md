# NR-26 cb2179f2 Windows PDF·인용 편집 타입 검사

고정 제품 cb2179f23902ab95877875a84fc71435b2ebd538, 트리 ebebcdec54d3138e2027ad94c7ec819d76778c77. 분리 아카이브 SHA-256 1569339cfdfdf41455a814b9eb827f0599aeb6ae9d0361edc0b161e02526284b. 준비 엔진 2d33cc40da36477e의 256개 패치와 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539를 대조했다.

Windows GNU Rust/Cargo 1.93.1과 기존 전용 오프라인 캐시로 정확한 앱 매니페스트에서 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu를 순차 실행했다.

| 추가 인자 | 종료 | 원시 로그 SHA-256 |
| --- | --- | --- |
| --all-targets | 0 | fd00d67ef2a0296a52b51c0643e8fd7f3ee20c8606aa813205f7599eada7ad8c |
| --test native_r10_context_boundary | 0 | cfe382cfd89ad98745dc9810e56313bcde33c1629f4b5c274a55915741e8c6fb |
| --all-targets --features native-isolated-desktop-tests,model-loopback-tests | 0 | 4ff40d27298060ea831fc1c427cf676895ccb47d90a7b8ed24e54625c4ff2ea7 |

분리된 PDF 확인 하니스와 편집기 타깃은 두 전체 구성에서 타입 검사를 통과했고 컴파일러 경고는 남았다. Excel 승인·Git 기록 및 기존 인용 적용 하니스는 기본 R10 구성에서 타입 검사를 통과했다. 현재 커밋의 실행 가능한 기존 R10 산출물을 찾지 못했고 전용 출력 캐시에 Gitoxide rlib도 없었다. 이전 소스의 EXE는 사용하지 않았다. 무거운 코드 생성·링크 없이 진행하는 범위에서 R10 실행 회귀는 미실행이다. 실제 PDF 창·앱 링크·설치도 미실행이다.

build/task17/cb2179f2/run-with-local-cache.ps1의 check, check-r10, check-isolated로 재현한다. 원시 로그와 명령·결과 JSON은 각각 check-09f804ee-3a1e-42dc-a85a-30f712196958, check-r10-10d8ce6c-0823-4e0f-93e0-d4caf1d3cfe3, check-isolated-16ebcd52-ae7f-4e19-a5bc-769f1a4d905a에 있다. 제품 소스, 공유 main 및 진행표는 수정하지 않았다.
