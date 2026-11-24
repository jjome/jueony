# NR-17 G070 숨김 끝 문단의 페이지 소유

검수 기준은 `0a5d7f17e5b00144a59416a6da8330eccc7bb7d8`이다. [이전 구현 기록](../../92-terminal-paragraph-page-owner.md)과 구현 커밋 `62f6ca5a`의 합성 표 시나리오를 대조했다. 검증된 준비 엔진 `51a97fdb577378f1`은 고정 원본 `1a76570e833917d15817415a53c09ad61ab3203f`과 패치 254개를 사용한다. `hidden-paragraph-page-owner.patch`의 SHA-256은 `13df5f1c5493ef4560866f3806be6a3bd2c748e50a1fc531dac686994e310b6b`이다.

기존 조판기가 제거한 끝 빈 쪽의 문단 ID는 `hidden_empty_paras`에 남는다. 정상 배치 조회가 비어 있고 이 목록에 등록된 빈 문단에만, 앞선 실제 본문 항목의 마지막 물리 쪽을 사용한다. 페이지 수와 렌더 항목은 기존 조판 결과를 따른다.

원본 프로젝트의 이전 합성 출력 `build/completion-n013/equal-columns`에서 HWPX 세 파일을 복사했다. 원래 파일명과 SHA-256은 아래와 같다. 회귀 파일명에는 `g070-` 접두어를 붙였다. HWP 입력은 이 HWPX를 고정 엔진으로 저장하고 다시 열어 만든다.

| 이전 파일 | SHA-256 |
| --- | --- |
| `equal-long-owned.hwpx` | `671a2e42b42c1d50a71c08bce13d29f583cc9a0a99e83a33e6af9d50314eca31` |
| `equal-long-later-section.hwpx` | `8340af6361272b668ffb02e6d9268aa1262a52b9e0471a3ff0d544c25c62f980` |
| `equal-long-text-tail.hwpx` | `d0515ed661bc5c11ca0058f145a0fb82daee31d0ca4593a75933b5edb769c29c` |

래퍼 테스트는 실제 엔진의 논리 문단 페이지를 물리 배치의 표 앵커와 대조한다. 첫 구역과 뒤 구역의 전역 페이지를 확인하고, 잘못된 주소가 오류를 반환하는지 검사한다. 화면에 표시되는 후속 글줄은 대조군으로 사용한다. 제품 통합 테스트는 일반 본문을 편집하고 작업 사본을 새로 저장한 뒤 별도 편집기에서 재열기한다. 제품 Undo로 원복한 사본의 저장·재열기와 원본 바이트도 검사한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g070/target --lib g070 -- --nocapture
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g070/target --test native_multipage_storage -- --nocapture
```

`TEMP`와 `TMP`는 격리된 `build/g070/profiles`를 가리킨다. Windows GNU 오프라인 실행에서 래퍼 표적 2건과 네이티브 저장 통합 10건이 모두 통과했다. 실행 로그는 `build/g070/engine.log`, `build/g070/wrapper-final.log`, `build/g070/product.log`이다.

| 두 형식에 공통인 배치 | 전체 쪽 수 | 소유 쪽 번호 | 편집 후 저장 전과 재열기 후 배치 SHA-256 |
| --- | ---: | ---: | --- |
| 첫 구역의 숨김 끝 문단 | 2 | 2 | `7c183daf08580f5edbe54891ef7d0f9550221f3b649dbaf8d7ee9555db4869da` |
| 뒤 구역의 숨김 끝 문단 | 3 | 3 | `6b2fb6b436cecd505ed3a374cff20c6801ace8e3295ab79e3ca3121c7bf88b77` |

실행 로그의 소유 페이지 인덱스는 0부터 센다. 두 시료는 이전부터 본문 영역을 넘는 긴 표를 사용한다. `LAYOUT_OVERFLOW` 74.2px 진단은 저장·재열기 전후 동일하게 관측됐다. 이 검수는 페이지 소유와 배치 보존을 대상으로 하며 독립 한글과 Win32 메뉴 조작은 실행하지 않았다.
