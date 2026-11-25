# NR-13 A028 · 본문 구역 나누기 Win32 모델 메뉴

기준 `a2accde5`. 모델 메뉴 `1666`을 기존 Windows 승인 흐름에 연결했다. 기존 1653–1665, OCR·인쇄 명령을 유지했다.

한 단 일반 본문의 문단 안에서 선택이 없는 캐럿만 검토한다. 첫 확인창은 구역·쪽·본문을 로컬에 표시한다. N045 동의 후 OpenAI 호환 요청에는 고정 프롬프트, 일반 모델 메타데이터, 도구 `split_body_section`과 고정 슬롯 0의 스키마만 넣는다. 도구 응답은 정확히 슬롯 0이어야 한다. 원문·구역·캐럿은 로컬에만 보관한다. 별도 편집 승인 이후 현재 탭·문서 리비전·원래 캐럿·실제 쪽을 다시 확인하고 A028 내부 승인 토큰을 소비한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native `
  -- --test-threads=1 --nocapture native_openai_a028_section_break win32_menu_ids_match
```

준비 엔진 `2d33cc40da36477e`의 공식 256패치 캐시를 재사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 합성 문서와 loopback 전용 키를 사용하며 실제 외부 모델은 호출하지 않는다. 원시 로그는 `build/a028-section-break-menu/test.log`다.

Windows GNU 표적 2개 통과, 실패 0, 3.42초. HWP·HWPX 각각 보호 문단, 대상 확인 취소, N045 취소 시 전송 없음, 추가 인자 응답 거절, 편집 취소, 캐럿 stale, 승인 적용을 확인했다. 적용본 저장·재열기에서 앞뒤 본문과 인접 구역 설정이 보존됐고 일반 Undo 한 번으로 2쪽을 복원했다. 전체 스위트와 외부 한글은 미실행이다.
