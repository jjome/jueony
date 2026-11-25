# NR-13 A024 최신 기준 이식

기준 `78a9b4bc5d51c44c8518e85128e8496374827cb5`. 내부 승인 `bb57b359`, 정규 AI 메뉴 `8fa42109` 순으로 이식했다. `window.rs`, 모델 요청, OpenAI 단일 슬롯 등록 및 승인 등록의 충돌을 해결했다. A041 `1650`, A038 `1652`, 기존 형식·매크로 흐름을 보존했고 A024 `1653`을 추가했다. 메뉴 enum 132개와 기준의 기존 번호를 대조했다.

공식 엔진 `2d33cc40da36477e` 256패치. B178을 검증한 04 준비본의 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`와 `src` 파일 1,441개를 독립 사본에서 확인했다. 04 Cargo 산출물의 종속 경로는 다른 작업트리를 가리켰으므로 독립 캐시를 사용했다. Windows GNU Rust 1.93.1, 오프라인 단일 잡과 가용 메모리 2GiB 링크 가드를 사용했다.

## 재현

```powershell
cargo test --no-run --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo build --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
cargo test --no-run --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --test native_r10_context_boundary
```

격리 Win32 시험은 폐기 프로필, 합성 키·문서와 `127.0.0.1`을 사용한다. 시험 바이너리에서 `native_openai_a024_header_footer_bold_menu`와 `native_openai_a023_header_footer_alignment_menu`를 `--ignored --test-threads=1 --nocapture`, `win32_menu_ids_match_only_genuine_menu_commands`를 `--test-threads=1 --nocapture`로 실행한다.

## 결과

첫 링크 시도는 가용 메모리 2GiB 미만에서 가드 종료 코드 125로 보류됐다. 메모리 회복 후 같은 캐시에서 계속 진행해 통합 시험 바이너리와 일반 `--bin` 빌드가 성공했다.

Win32 표적 3개 통과. A024와 A023 모두 합성 HWP·HWPX에서 전송·편집 취소, 잘못된 응답 속성 또는 슬롯, 다른 탭과 오래된 리비전, 머리말과 꼬리말의 개별 승인, 같은 형식 사본 재열기, 원본 바이트와 단일 Undo를 확인했다. 전체 메뉴 매핑도 통과했다.

- `build/g124/a024-integration-wire-a024.log` SHA-256 `bde678a019a2ad281da1905cb7a14678a6717d1680eb945d440e167aec9796b1`
- `build/g124/a024-integration-wire-a023.log` SHA-256 `36e2b492ecba98652c2d3b0837c2527cefff969100231c48ff97641968f02192`
- `build/g124/a024-integration-wire-menu.log` SHA-256 `8ea9f994d8e538b1d30f8c7afd73046d0920c640f0ea1154e184dd0e8a333cf1`
- `build/g124/a024-integration-bin-build.log` SHA-256 `c4bbfc9110a774fbbbe399b3db44f9ac4a3369d5247333f7fc938977d4ef3a5b`

R10 shim 타입과 시험 바이너리 링크가 통과했고, `r10_context_permission_and_review_lifetime` 1개가 통과했다. `build/g124/a024-integration-r10-window.log` SHA-256 `27b50ef846430b8ad648bc608f9b708073983837c172381ae4c91b4de960fdff`. 운영 서비스, 전체 Cargo, 이 후보에서의 A041/A038 별도 Win32 표적은 미실행이다.
