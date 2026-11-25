# NR-26 b51cc3d5 Windows 이력·이름 변경 통합 타입 검사

제품 `b51cc3d5baab17e88b652c5328799cfca141b8d8`, 트리 `c89e22ed664d7aa91eae687850a77f637b066fb9`. 분리 아카이브 커밋 ID와 SHA-256 `90e54c5e15d35920fb8934695a2f83f9c486392e5a6c533a7f91474008d59df0`를 대조했다. 고정 엔진 `2d33cc40da36477e`의 256개 패치와 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`, 앱 잠금 파일 SHA-256 `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7`을 확인했다.

기존 전용 오프라인 캐시와 Cargo 출력을 재사용해 Windows GNU Rust/Cargo 1.93.1에서 `cargo check --release --locked --offline -j1 --target x86_64-pc-windows-gnu --all-targets`를 분리 스냅샷의 `apps/editor-native/Cargo.toml`에 실행했다. **종료 코드 0**, 4분 11초였다. 컴파일러 경고는 남았으며 이번 명령에서 타입 오류는 없었다. 한글 버전 이름과 복원, 우측 비교 요약, 업무 트리 문서 이름 변경의 통합 코드는 이 타입 검사에 포함된다. 격리 HWND 실행, 실제 복원·이름 변경, 앱·설치 링크 및 실환경 검수는 미실행이다.

`build/task17/b51cc3d5/run-with-local-cache.ps1 -Mode check`를 실행했다. `source.json`과 `check-6e39bd20-c547-46bf-9b4a-047e7f196f1d`의 `command.json`, `result.json`, `output.log`를 보관했다. 원시 로그 SHA-256은 `1dc87afd60842243abcb87eebfd5709643cc616d098e78b4e41bd55677e08c38`이다. 공용 main·진행표·원격은 수정하지 않았다.
