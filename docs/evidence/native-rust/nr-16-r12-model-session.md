# NR-16 R12 모델 요청과 검토 수명

고정 기준은 `f9f2639df4c3726ee1ebd09d2b4ac774da92c226`, 검증한 소스는 `7dc0eef0a227095993e47268cf6cecdedc2ad174`다. 브랜치 `codex/jueony-parallel-01-tabs`의 지정 worktree에서 검증했다.

`ModelSession`은 HWND 없이 작업의 시작·취소·완료, 요청 ID, 검토 ID, 승인 대기 상태를 소유한다. Window는 각 요청 ID를 상태 확인 타이머에 연결하고 현재 ID의 완료만 처리한다. 검토 모달이 끝나면 동일한 검토 ID의 승인만 적용 메시지로 보낸다. 본문 버전·선택 확인과 실제 문서 반영은 기존 검토 경로에서 검사한다. 기관 전송 정책, 임시 자료의 전송 승인, 동일 형식 사본 사전 검사의 구현은 기준과 일치한다.

## Windows 검증

Windows GNU Rust 1.93.1, 검증된 준비 엔진 `51a97fdb577378f1`과 지정 worktree의 기존 빌드 캐시를 사용했다. 기본 기능 오프라인 빌드와 격리 Win32 테스트 바이너리 빌드가 종료 코드 0이었다.

```powershell
cargo build --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

| 검증 범위 | 통과 |
| --- | ---: |
| OpenAI·Claude·Gemini·HyperCLOVA X의 합성 WinHTTP 요청, 승인 적용과 취소 | 4 |
| 이전 요청의 타이머가 현재 요청을 소비하지 않는 OpenAI 회귀 | 위 4건에 포함 |
| 승인 중 업무 변경, 잘못된 검토 ID 및 적용 재전달, 오래된 문서·선택, 창 닫기, 공급자 구조화 오류 | 3 |
| N045 허용·거절·미설정, 폴더를 연결하지 않은 임시 자료 승인, 양형식 사본 실패 시 원본과 Undo 보존, 양형식 탭 상태 | 4 |

각 필터는 합성 키와 임시 프로필을 둔 별도 비활성 데스크톱에서 `--nocapture --test-threads=1`로 실행했다. 데스크톱이나 루프백을 요구하는 기본 제외 필터에는 `--ignored`를 추가했다. 11개 필터가 모두 종료 코드 0이었다. 실제 계정·키·외부망, 물리 입력, 전체 Cargo 및 최적화 릴리스는 미실행이다. Windows 쪽 모델·자료·키 승인 UI와 문서 적용 호출의 전체 분리는 R12 후속 범위다.

| `build/rhwp-wrap` 검증 로그 | SHA-256 |
| --- | --- |
| `r12-model-session-final-default-build.log` | `7a4c77c64692318c10f6dd1c204f5a246a15894a45a22e8ba261d3b59a41340d` |
| `r12-model-session-final-featured-build.log` | `c6b68210d3f76c4789e6265a0fdebf558a69c7523009e0ea98242989ea146858` |
| `r12-model-session-final-win32-status.log` | `dcb35d4942ea546fb4fc4b7d7a0f20022cd9a5775b57ece1e5c7234e319dc7da` |
| `r12-model-session-final-openai.log` | `66c00ad87140525a0c56418ca4d2f058e01d7731db07047cd7482951b913d4d2` |
| `r12-model-session-final-review.log` | `71ec37a4b386216b4c048a5819d20a0c7668d94c4f8872cf6b3431bfb788496f` |
