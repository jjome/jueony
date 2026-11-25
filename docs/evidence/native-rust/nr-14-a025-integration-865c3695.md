# NR-14·21 A025 최신 기준 통합

기준 `865c369541ec2d417da4b3bc77ecd3ce432b8ba1`. 구현 `8a4637ab0e20753aae287dc71f8295bad5bf5198`, R10 타입 선언 `7020189130f9918bd47cb72fdf35c48ea033f7b4`. `preview.rs`의 유일한 충돌에서 기존 G125 현재 쪽 감사 모듈과 A025 `HeaderFooterTextReview` 재노출을 보존했다. R10 초기화에는 기준의 `source_identity` 수정이 이미 있으며 후보는 타입 선언 한 줄만 추가한다.

기존 ID `1653–1657`, `1702`, `1801–1802`를 유지하고 `1658`을 A025에 등록했다. Windows GNU Rust 1.93.1, 공식 엔진 `2d33cc40da36477e` 256패치, 기존 독립 오프라인 캐시와 2GiB 링크 가드를 사용한다.

## 재현

```powershell
cargo test --no-run --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo check --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
cargo check --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --test native_r10_context_boundary
```

격리 Win32 실행에서 폐기 프로필, 합성 HWP·HWPX, 합성 키와 `127.0.0.1`을 사용한다. 기존 `native_openai_a025_header_footer_text_menu` 및 `native_openai_a023_header_footer_alignment_menu`는 `--ignored --test-threads=1 --nocapture`, `win32_menu_ids_match_only_genuine_menu_commands`는 `--test-threads=1 --nocapture`로 실행한다.

## 결과

기존 Win32 표적 3개 통과, 실패 0개. A025 합성 HWP·HWPX에서 혼합 스타일, 전송·편집 취소, 잘못된 응답, 오래된 탭·리비전, 줄 넘침 복구를 재검증했다. 사용자 입력 저장·재열기에서 원본과 형제 슬롯을 보존했고 Undo 한 번을 확인했다. A023 양형식과 전체 메뉴 매핑도 통과했다. enum 번호 139개는 고유하며 기존 번호를 보존했다.

일반 `--bin` 메타데이터와 R10 타입 검사가 각각 종료 코드 0을 반환했다. R10 실행과 운영 공급자는 미실행이다.

- `build/g124/a025-final-wire-a025.log` SHA-256 `652117647c9815956e296338fd4b6c4a57ff41838123179a2eedc6e76374d6fe`
- `build/g124/a025-final-wire-a023.log` SHA-256 `944bb40cc6ba5156d57eed0decc8e507055d398c4ecf9c98796a2056c8f5972a`
- `build/g124/a025-final-wire-menu.log` SHA-256 `54291118def0b50c7bf4a33358da078a6df2ee45a95e9543042c28074e957208`
- `build/g124/a025-final-bin-check.log` SHA-256 `74e190133c31acf5bbfd95fb6e23305e9583620eb9e56de884a3e1a83939ccf2`
- `build/g124/a025-final-r10-check.log` SHA-256 `eb364695e43f22fa35278ea4662816404789b9266d3848c0185533f7b4e74bd0`
