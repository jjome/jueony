# NR-15 B178 · 256패치 Windows 표적 재검증

제품 후보 `1c2ca9471ad175173127faad416330d093df15d9`. 이 후속은 래퍼 단위 테스트에 양축, 잘못된 주소, 인접 구역을 추가한다. 도형 IR 전체 비교에 반대축·꼭짓점·채움·선이 포함된다. 테스트의 기대 결과에는 HWP/HWPX 동일 형식 재열기, 인접 구역 모델 및 텍스트, 기존 체크포인트로 원래 바이트를 되돌리는 동작이 포함된다.

래퍼가 실제로 참조하는 `build/rhwp-wrap/pinned-rhwp`를 공식 스크립트로 준비했다. `scripts/Test-NativePreparedEngine.ps1 -PreparedEngine build/rhwp-wrap/pinned-rhwp -ReferenceEngine build/b178-vendor/overlay`가 통과했다. 준비 ID `b6aa318a7e40efc6`, 256패치, 소스 2,117개다. 추가 패치 SHA-256은 `18b03305f35e2b99a375c9863c1916f749ce267696f6234aca5d297e4f42bb29`다. 로그는 `build/b178-vendor/wrapper-manifest-check.log`다.

다른 빌드가 실행되는 동안 첫 Cargo 진입 직전 약 0.58GiB를 관측했다. 재시도에서도 진입 시점의 메모리가 2GiB 미만이어서 양쪽 모두 Cargo 호출 전에 중단했다. 새 링크와 새 테스트 실행은 미실행이다. 기존 255패치 시료 결과는 이 후보의 실행 증거로 사용하지 않았다.

## 재현

충분한 메모리가 확보된 Windows GNU Rust 1.93.1 환경에서 공식 256패치 준비 확인 후 실행한다. 표적 링크에도 가용 물리 메모리 2GiB 확인을 둔다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path engine/rhwp-wrap/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --lib direct_rectangle_axis_preserves_owner_and_checkpoint_in_both_formats `
  -- --test-threads=1 --nocapture
```

## Windows 후속 실행

후보 `525aba748c1350694bb4040597130718be15549b`의 `cargo check --locked --offline --jobs 1 --tests`가 통과했다. 래퍼가 읽은 준비 매니페스트 SHA-256은 `ca6654888fff9d65314e87eddf42142c606d0b4a19554b7027b9d87d5822833a`다. 메모리 가드가 첫 표적 링크를 중단했다. 가용 메모리 약 4.08GiB에서 같은 산출물로 재시도해 링크와 시험 실행이 완료됐다.

표적 1개 실행, 0개 통과. 첫 HWP 사례의 동일 크기 요청이 `Ok(false)` 대신 `Err(UnsupportedContent)`를 반환했다. 별도 진단 재실행에서 구역 raw 재구축 검사는 통과했고, 실제 Rectangle은 `flip=0x00080000`인 동시에 수평·수직 반전과 회전이 모두 꺼져 있었으며 배치 변환은 항등이었다. 현재 patch의 `flip != 0` 조건이 원시 상위 비트까지 반전으로 간주한다. 수정 후보에서는 실제 반전 비트와 파싱된 회전·반전 상태를 검사하고 원시 상위 비트를 보존해야 한다. 이 보고의 재현 입력과 정확한 256패치 후보는 유지했다.

후속 HWP 실제 변경·재열기·복원 및 HWPX 사례는 첫 실패 이후 실행되지 않았다. 로그는 `build/b178-vendor/wrapper-check-resume.log`와 `build/b178-vendor/wrapper-target-resume.log`다.

## 실제 반전 판정 수정

`6a40151556a411a1b036f5c17e9361351836aefc`에서 재현한 결함을 수정했다. HWP 파서가 수평·수직 반전으로 읽는 하위 두 비트와 파싱된 반전 플래그를 검사한다. 기존 회전과 변환 제한을 유지하며, `0x00080000` 상위 저장 비트를 포함한 원시 필드에는 대입하지 않는다.

공식 준비 ID `2d33cc40da36477e`, upstream `1a76570e833917d15817415a53c09ad61ab3203f`, 패치 256개. Rectangle 패치 SHA-256은 `333f5dd8059624e64d040c6b9ca4b97d3f3fe11d68cacd683fbe9e1a0c0277d5`, 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 이전 후보의 독립 사본에서 이전 Rectangle 패치를 되돌리고 수정 패치 적용 및 역적용 검사를 실행했다. 이전 공식 255개 패치의 순서와 해시, 새 준비본과 독립 사본의 파일 2,117개 SHA-256이 일치했다.

Windows GNU 오프라인 단일 잡 래퍼 표적이 1개 통과했다(실패 0, 115개 필터 제외, 실행 1.92초). HWP·HWPX 각각 동일값 무변경, 0 거절, 너비 9000→10000, 높이 6000→7000, 전체 도형 IR·반대축·꼭짓점·인접 구역 비교, 저장·재열기, 체크포인트 복원을 통과했다. 실제 수평 및 수직 반전 비트, 반전 플래그, 회전, 그룹 수준, 중복 Shape와 잘못된 주소·stale 치수도 거절됐다. HWP 표적은 원래 상위 저장 비트가 들어 있음을 별도로 확인한다. Win32와 앱 Undo 이력은 범위 밖이다.

로그는 `build/b178-vendor/flip-prepare.log`, `build/b178-vendor/flip-manifest-check.log`, `build/b178-vendor/flip-target.log`다.
