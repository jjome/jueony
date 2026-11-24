# 899a6edd 네이티브 편집기 다섯 기능 통합

| 기능 | 원본 끝 커밋 | 통합 구현 |
| --- | --- | --- |
| G115·G118 단어 삭제 | `cb653413` | `9bd668d5` |
| WorkspaceSession | `14bbacdf` | `188f59f7`, `88388d70` |
| 다음 문단 스타일 | `949687b4` | `8424d411`, `f7af839d` |
| G100 안전한 새 각주 | `ef6b6f4b` | `61b3ab80`, `1a4876a9` |
| 폴더 없는 임시 참고 파일 | `c11c5df2` | `1b6e534c` |

검증 대상은 `1b6e534cc77215d1c6813b246e597ba3f14a7d78`이다. 메뉴 1530은 문단 스타일 사본 내보내기, 1548은 표 제목행·쪽 나눔, 1549는 전체 구역 용지 설정이다. 새 각주 삽입은 1565다.

## 격리 Win32

준비 엔진 매니페스트의 패치 254개를 현재 기준과 대조했다. Windows GNU Rust 1.93.1에서 `native-isolated-desktop-tests,model-loopback-tests` 하니스를 빌드해 임시 프로필과 비활성 데스크톱에서 실행했다. 각 필터는 별도 테스트 프로세스에서 `--include-ignored --test-threads=1 --nocapture`로 실행했다.

- 단어 삭제, 다음 스타일 Enter 적용, 새 각주는 HWP·HWPX에서 Undo와 저장·재열기를 확인했다.
- 임시 참고 파일은 HWP·HWPX·TXT·MD의 승인 발췌가 로컬 루프백에만 도달했다. 파일 선택과 승인 취소, 선택 창 닫기, 승인 중 채팅·업무 전환 또는 원본 교체 시 작업자가 시작되지 않았다.
- 업무·채팅 모달의 정확한 ID, 파일·업무별 문서 보기, 현재 파일 저장 실패·경로 재연결, 탭 격리, Agent 검토 창과 기관 정책 차단을 확인했다.
- 스타일 사본 왕복, 표 제목행, 전체 구역 용지, 메뉴 ID, 최신 유효 복구본 선택 및 실제 강제 종료 후 HWP·HWPX 재시작 복구를 확인했다.
- PDF·DOCX·XLSX 혼합 참고 및 판본 충돌·근거 부족 회귀는 첫 실행에서 Poppler 경로 누락으로 중단됐다. 검증된 로컬 Poppler의 SHA-256을 대조해 두 필터를 재실행했고 모두 통과했다.

표적 필터 19개가 최종 통과했다. 통합 로그는 작업 트리의 무시 경로 `build/rhwp-wrap/five-way/`에 있다. 필터별 로그와 `win32-status.log`를 사용하며 PDF 두 필터의 최종 결과는 `win32-pdf-status.log`, 강제 종료 검사는 `recovery-process.log`에 있다.

## 일반 릴리스와 전체 Cargo

별도 Cargo 홈, 타깃 디렉터리, 임시 프로필 및 파일 경로에서 Windows GNU Rust 1.93.1로 아래 명령을 실행했다. 세 명령 모두 종료 코드 0이었다.

| 명령 | 결과 | 로그 |
| --- | --- | --- |
| 기본 기능 앱 릴리스 빌드 | 성공 | `cargo-Release.log` |
| 앱 전체 릴리스 Cargo 테스트 | 387 통과, 0 실패, 기본 실행에서 27 무시 | `cargo-Full.log` |
| 엔진 래퍼 전체 릴리스 Cargo 테스트 | 125 통과, 0 실패, 0 무시 | `cargo-Wrapper.log` |

격리 Win32와 모델 루프백 기능을 활성화한 Cargo 테스트 바이너리의 별도 릴리스 `--no-run` 빌드도 종료 코드 0이었다. 로그는 `cargo-Featured.log`다.

```powershell
$common = '--release','--locked','--offline','--jobs','3','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/five-way/cargo-target'
cargo build @common --manifest-path apps/editor-native/Cargo.toml
cargo test @common --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml -- --test-threads=1
```

물리 두벌식, 한컴 한글 비교, 실제 기관 계정과 외부 전송은 미실행이다. 루프백 테스트는 합성 모델 설정과 문서만 사용했다.
