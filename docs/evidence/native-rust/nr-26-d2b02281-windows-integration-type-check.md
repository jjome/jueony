# NR-26 d2b02281 Windows 통합 타입 검사

제품 `d2b02281ed2a3589fa204f039bad26fa7e35e953`, 트리 `34ca8f9f530b42b4e8799c13a4a7afe3abb29cd6`. 분리 아카이브의 커밋 ID와 SHA-256 `447e0f8fceab9d9e17b8811ab24c9026be77189d9dac35e4755b1c035f1abbdd`를 대조했다. 기존 준비 엔진 `2d33cc40da36477e`의 256개 패치 및 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 확인했다. 앱 잠금 파일 SHA-256은 `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7`이다.

Windows GNU Rust/Cargo 1.93.1로 정확한 스냅샷의 앱 매니페스트에 `cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets`를 실행했다. 작업 17의 기존 오프라인 레지스트리와 출력 캐시를 재사용했다. **종료 코드 0**, 5분 57초였다. HWP/HWPX/XLSX 작업자, 열린 업무 문서 이름 변경, 새 폴더, 일반 최초 저장, 한글 버전 이름·복원·오른쪽 비교 요약의 통합 소스에서 타입 오류는 관찰되지 않았다. 컴파일러 경고가 남았다. 기본 기능의 타입 검사이므로 추가 기능 전용 테스트나 실제 HWND, 제품 링크, 설치 및 동작 검수는 이번에 실행하지 않았다.

실행기는 `build/task17/d2b02281/run-with-local-cache.ps1 -Mode check`다. 같은 루트의 `source.json`과 `check-686739d1-e55b-4d39-9aa4-9d431ae19ea9`의 명령·결과 JSON, `output.log`를 보관했다. 원시 로그 SHA-256 `5e925eed1b994508d698d1b11f3aecfb65a08c0c7e493240ff69951635191d76`. 제품 소스, 공유 main·진행표 및 원격은 수정하지 않았다.
