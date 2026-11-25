# NR-12 A050 병합 주 셀 문단 길이 변경

기준 `ae2a2fb626df80fe188622ab485ec43b78ad5c4b`. 기존 Win32 메뉴 1615에서 사용자가 단일 글자 모양의 가로 병합 주 셀 두 번째 문단 `둘째`를 지정한다. 합성 WinHTTP 응답은 승인된 슬롯의 교체문만 제안한다. 같은 길이 `새말`, 짧은 `새`, 긴 `새로운말`, 빈 문자열을 각각 적용한다. 빈 제안은 비교창에 `(빈 문자열)`로 표시한다.

빈 문자열은 기존 글자 삭제 명령으로 처리하고 원래 문단을 유지한다. 래퍼는 편집 전후 소유 쪽과 예상 표·본문·자원 모델을 대조해 불일치 시 원복한다. 실제 적용 전에 동형식 격리 사본을 편집하여 저장·재열기한다. 빈 문단은 글자가 화면에 그려지지 않으므로 저장된 문단 스타일·문단 모양·글자 모양 ID도 대조한다.

격리 Win32 표적에서 적용 및 한 번 Undo 각각의 새 사본을 재열어 문단 주소와 원문, 서식 ID, 이웃 문단과 셀, 병합 격자 및 치수를 대조한다. 대상 텍스트 런의 문자열과 폭만 배치 비교에서 보정하며 빈 문자열은 대상 런만 제외한다. 두 번째 Undo에서 문서 버전이 바뀌지 않아야 한다. 기관 정책 제한, 주소 주입, 승인 취소, 승인 뒤 선택 변경, 늦은 파일 잠금에서 개정과 원본 바이트가 보존되는지도 두 형식에서 확인한다.

## 재현

준비 엔진 `2d33cc40da36477e` (256패치), Windows GNU Rust 1.93.1 및 LLVM-MinGW를 사용한다. 폐기용 프로필과 별도 비활성 데스크톱에서 합성 자료·키와 IPv4 localhost만 사용한다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --offline --locked --release -j 1 --config profile.release.opt-level=0 `
  --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a031-a032/target `
  --features native-isolated-desktop-tests,model-loopback-tests --no-run
& $exe native_openai_replace_primary_release_menu --ignored --test-threads=1 --nocapture
& $exe native_openai_a050_single_character_menu --ignored --test-threads=1 --nocapture
```

`$exe`에는 Cargo 출력의 편집기 테스트 바이너리를 지정한다. 혼합 글자 모양, 복합 표, 별도 설치 프로그램, 외부 모델 및 한글 2024 직접 비교는 이 검사의 범위 밖이다.

## 결과

오프라인 Windows 표적 빌드와 Win32 검사 2개가 모두 종료 코드 0을 반환했다. 지정 문단 검사에서 형식별 9개, 한 글자 회귀에서 형식별 6개 시나리오를 실행했다. 테스트 바이너리 SHA-256은 `66a809026d2b8f55f962764152424babedfb8d83c88f2b65a85547b827a6692b`이다.

- `build/rhwp-wrap/a031-a032/a050-length-verified-build.log` SHA-256 `cff1bc14a54558fff49b1d2359fb0e205341b4cc1b2c3f0ee02f486bab8abfb8`
- `build/rhwp-wrap/a031-a032/a050-length-win32.log` SHA-256 `420c395fc96747d54329e322b1bc1ed326c67f98eefdb0379d0c20f706f9f8cc`
- `build/rhwp-wrap/a031-a032/a050-length-char-win32.log` SHA-256 `36ad46a97156501fc04423711ab8f10be394a3e6b5de093ef30d7f1105bdbe92`
