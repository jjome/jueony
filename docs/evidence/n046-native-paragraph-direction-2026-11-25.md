# N046 Windows 네이티브 문단 글 방향 재검수

기준 커밋은 `b0c6bd35`이다. 고정 엔진의 준비 매니페스트에서 기준 커밋 `1a76570e833917d15817415a53c09ad61ab3203f`, 소스 ID `51a97fdb577378f1`, 패치 254개의 이름과 SHA-256을 대조했다. 엔진과 래퍼 저장 동작은 그대로 두고 합성 회귀를 추가했다.

같은 라틴 문자, 히브리어, 숫자 본문을 가진 다섯 HWPX를 생성했다. 재열기마다 실제 본문 문단이 참조하는 모양에서 방향, 방향 마스크 `0x0C`, 별도로 켠 자동 간격 비트 `0x10`을 검사했다. 쪽 수와 첫 쪽 전체 `PageLayout`을 각 입력의 HWPX 재열기 결과와 직접 비교했다.

| HWPX 입력 | HWPX 저장·재열기 | HWP5 저장·재열기 |
| --- | --- | --- |
| 속성 생략 | 생략 유지 | 방향 비트 `0x00`, HWPX 역변환에서도 생략 |
| LTR | LTR 유지 | `0x08`, HWPX 역변환 LTR |
| RTL | RTL 유지 | `0x04`, HWPX 역변환 RTL |
| AUTO | 명시 AUTO 유지 | `ContentLoss` |
| FutureDirection | 철자까지 유지 | `ContentLoss` |

두 거절에서 메모리 모델과 조판이 그대로이고 이후 HWPX 저장·재열기가 가능한지 검사했다. 형식 변환 중 쪽 모델 비교는 방향별 자체 기준에서 수행했다. 방향별 렌더링 차이나 실제 RTL 셰이핑은 이 회귀의 검증 범위 밖이다. 기존 독립 HWP5 비트·한글 실측은 [파일 저장과 표 편집 검수](../file-table-verification-2026-11-08.md)에 있으며, 이번에는 외부 앱과 사용자 자료를 사용하지 않았다.

준비된 Windows GNU Rust 1.93.1과 llvm-mingw로 `rustc --test --edition 2021 --target x86_64-pc-windows-gnu --crate-name rhwp_wrap engine/rhwp-wrap/src/lib.rs`를 실행했다. 캐시된 의존성 rlib를 `--extern`으로 링크했고 빌드와 실행 로그는 worktree의 `build/rhwp-wrap/n046`에 뒀다. 동일 바이너리에서 아래 두 검사를 실행했다.

```powershell
& build/rhwp-wrap/n046/wrapper-tests.exe hwpx_paragraph_text_direction
& build/rhwp-wrap/n046/wrapper-tests.exe --test-threads=2
```

Cargo 환경에서는 준비된 엔진으로 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --jobs 2 -- --test-threads=2`를 재현 명령으로 사용할 수 있다. 전체 Cargo 빌드와 Win32 UI 저장·재열기는 이번에 실행하지 않았다.

단독 검사 1건과 래퍼 전체 102건이 통과했다. 전체 검사에는 빈 문단 쪽 나누기, G070 보이지 않는 끝 쪽 소유자의 저장·재열기와 Undo, 단색·홀짝·그러데이션·첫 쪽 PNG 배경, 교차 형식 문단 스타일이 포함됐다. 로그는 각각 `n046.log`와 `wrapper-all.log`이다.
