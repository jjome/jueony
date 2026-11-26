# NR-26 16차 256패치 Windows 통합 검수

기준 로컬 main `155fd7e761d9115d1a49eaa2db09fc48afa1eb59`에 `ce54d66f8 efe22b0f7 9991f00e5 1c975c022 da421da29 d802a461d`를 순서대로 적용했다. 충돌 없이 생성한 제품 후보는 `d2197995e7e21c08bdb064f797db14631a4104eb`, 트리는 `a529e2f79b5d53c9fec0018a10d261b8282d0216`다. G039 257패치 변경은 이후 검수 대상으로 남겼다.

전용 검수 경로는 `build/nr26/batch16`다. 정확한 후보 아카이브 `product.tar` SHA-256은 `ceb7f80c4486789c2440e8ecee8a60552f58307c63beb316dee4b51b4b7055f4`다. 아카이브를 `product`에 풀고 기존 rhwp 준비본 `2d33cc40da36477e` 256패치를 연결했다. 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이고 앱 Cargo.lock SHA-256은 `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7`다. 15차 제품 아카이브, Cargo 테스트 명령 프로필, EXE와 기존 준비본의 지문을 `preserved-before.json`에 기록했다. 이 배치의 타입 출력과 격리 앱 출력은 각각 새 경로에 둔다.

`git diff --check 155fd7e76 d2197995e` 통과. 자동 할당값을 포함한 MenuCommand ID 293개를 확인했고 중복은 0개다. 원시 결과는 `menu-check.log`다. 타입 검사 명령은 잠긴 오프라인 Windows GNU release `cargo check --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native`이며 격리 구성에는 `--tests --features native-isolated-desktop-tests,model-loopback-tests`를 더한다. 타입 및 실제 실행 결과는 별도 기록한다.
