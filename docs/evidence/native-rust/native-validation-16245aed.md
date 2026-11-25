# 16245aed Windows 릴리스 전체 타깃 정적 검사

제품 커밋 `16245aede23a635582a907cf3a4fa2171184947e`, Git 트리 `a7621c99e0835da240a216c9642531b096ecaa21`. 검사 전후 작업트리는 깨끗했다. 제품 메뉴의 OCR 1803, A042 1659, G125 1660, N016 셀 조회 시험과 내부 승인 모듈이 포함된 같은 트리를 검사했다. 기능 실행은 별도 검증이다.

Windows GNU Cargo·rustc 1.93.1에서 다음 명령은 **종료 코드 0**, 485.57초였다. 추가 기능 플래그를 사용하지 않았다.

```powershell
cargo check --release --all-targets --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/validation-16245aed/target
```

공식 준비 엔진 `2d33cc40da36477e`를 격리 경로에 복사하고 `scripts/Test-NativePreparedEngine.ps1`로 패치 256개와 소스 2,117개 파일의 SHA-256을 대조했다. 준비 매니페스트 SHA-256 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`. 기존 오프라인 레지스트리와 릴리스 캐시 사본을 사용했다. 첫 시도는 의존성 `proc-macro2` 빌드 스크립트를 링크할 때 `-lgcc_eh` 및 `-lgcc`를 찾지 못해 종료 101이었다. 기존 GNU 도구 체인의 `lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained`를 `LIBRARY_PATH`에 설정해 동일 명령을 재실행했다. 제품 소스와 잠금 파일 수정은 없었다.

로그 디렉터리 `build/validation-16245aed/`. `check.ps1`에 환경과 명령을, `git-after.log`에 검사 직후 SHA와 트리를 기록했다. 최종 `check.log` SHA-256 `f16295c0fb1c28655f2c47cf96d7ec25224c8183dda860dd13d3daf23a5242f0`. 입력 지문 `input-sha256.log` SHA-256 `a419e948fd4f3ea3ddb359da5cd92b6dfe33a0e3654469af3cf60ceafd856d95`. 첫 환경 오류는 `check-toolchain-first.log`에 있다. 제품 링크, 테스트 실행, 패키징은 미실행이다.
