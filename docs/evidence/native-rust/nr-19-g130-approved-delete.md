# NR-19 G130 승인 삭제 사본 검수

로컬 기준은 `f9f2639df4c3726ee1ebd09d2b4ac774da92c226`이다. 기존 `replace-copy --approve`와 로컬 MCP `jueony_save_edited_copy`에서 빈 교체문이 지원된다. 이번 변경은 두 진입점의 검수와 계약 설명을 보강한다.

## 재현

준비된 Windows GNU Rust 1.93.1과 LLVM-MinGW를 사용했다. 기존 준비 엔진의 253개 패치 해시와 추가 패치의 적용을 대조했다. Cargo 홈, 임시 경로, 빌드 출력은 이 작업 트리에 격리했다.

```powershell
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g130/target --bin jueony-doc
$cli = 'build/g130/target/x86_64-pc-windows-gnu/debug/jueony-doc.exe'
./scripts/Verify-NativeApprovedCopy.ps1 -Cli $cli -RuntimeDirectory $mingwBin -OutputDirectory build/g130/delete-exact -Delete
./scripts/Verify-NativeApprovedCopy.ps1 -Cli $cli -RuntimeDirectory $mingwBin -OutputDirectory build/g130/replacement-exact
```

`$mingwBin`은 검증한 LLVM-MinGW 런타임 디렉터리다. 대화상자에 접근할 수 있는 Windows 세션에서 실행한다. 검수기의 Win32 버튼 입력은 검수기가 시작한 자식 프로세스의 PID를 대조한 뒤 전달한다. 테스트 프로필에는 합성 값만 쓴다.

## 검수 범위

| 항목 | HWP 및 HWPX 공통 기대값 |
| --- | --- |
| 정확한 원문과 빈 교체문 승인 | 첫 문단 텍스트만 없어지고 문단 구조와 두 번째 문단이 유지된다. CLI·MCP의 반대 형식 사본을 각각 다시 연다. |
| 이미 빈 문단에 원문과 교체문을 빈 문자열로 승인 | 본문 변경 없이 새 사본을 저장한다. 원본 해시와 두 문단 상태가 유지된다. |
| 승인하지 않음 | CLI의 승인 인수 누락은 종료 2다. MCP 실제 승인 창에서 아니요를 누르면 취소를 반환한다. 사본은 생기지 않는다. |
| 정확한 원문 누락 또는 불일치 | 비어 있지 않은 문단에 빈 원문, 정규화만 다른 원문, 잘못된 해시를 제시하면 거절한다. MCP 교체문 필드 생략도 거절한다. |
| 범위 초과와 특수 입력 | 존재하지 않는 문단과 각주를 소유한 문단은 거절한다. 161자와 줄바꿈을 포함한 원문은 MCP 검토 제한으로 거절한다. CLI는 같은 입력의 원문 불일치를 거절한다. |
| 경로 보호 | 동일·기존 대상과 허용 루트 밖 MCP 경로를 거절한다. MCP 승인 대기 중 원본 이름 변경을 차단하고 선점한 대상의 바이트를 보존한다. |

실제 사용자 프로필·키·업무 자료, 기관 환경, 외부 MCP 클라이언트 및 한컴 한글 재열기는 이번 검수에서 사용하지 않았다.

## 실행 결과

고정 기준의 오프라인 빌드는 9분 47초에 종료 코드 0으로 끝났다. 같은 실행 파일로 삭제 검수 78개 기록과 기존 교체 회귀 50개 기록이 모두 `PASS`였다. 삭제 사본 네 개와 빈 문단 no-op 사본 네 개를 네이티브 CLI로 다시 열었다. 두 경우 모두 첫 문단은 비어 있고 두 번째 문단은 그대로였다. 두 MCP 자식은 EOF에서 종료 코드 0을 반환했다.

| 로컬 산출물 | SHA-256 |
| --- | --- |
| `build/g130/target/x86_64-pc-windows-gnu/debug/jueony-doc.exe` | `86615b05b9c21681dfab7212887e04cc227b779ef8b170932371d056fe9080d0` |
| `build/g130/f9f2639d-build.log` | `f11f2e87106a4b9f8c77129758441985d36adad8f7ec88a8f50122945b7ecc2c` |
| `build/g130/delete-exact/result.json` | `c8a784f4cbac8ceeb37ebf2df4cf4157c79c63d1b2fee4490ece3cee317a3223` |
| `build/g130/replacement-exact/result.json` | `1345955c82463f3b0ea04aa4b8e09557763dd3f73e9845ac36694dee359cf2f5` |

준비 엔진을 대조한 기록은 `build/g130/delete-engine.json`에 있다.
