# 8b24edc8 Windows 통합 검증

전용 ref `codex/jueony-02-integrate-20261125-0149`에서 세 후보가 충돌 없이 적용됐다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| NR-12 N003 병합 주 셀 분할 내부 승인 | `6675ea04` | `14ce05d9` |
| NR-06 G093/G102 저장 readback 잠금 | `15837c1f` | `58f3afee` |
| NR-18 G091 글상자·선택 복구 | `82452221` | `984141b6` |

제품 SHA는 `984141b6`이다. `369f277b`는 호환성 검사만 추가한다. 이전 태그와 길이, 24바이트 초안 ID, 문서 ID·리비전, SHA-256을 이전 형식대로 직접 구성하고 양형식의 실제 본문과 책갈피를 읽었다. 같은 문서 ID의 스키마 2 초안을 다른 ID로 발행한 뒤 두 원시 기록과 기존 책갈피가 분리됨을 확인했다. 이 검사는 현재 스키마 1 작성기에 의존하지 않는다.

## 검증 결과

- 격리 Win32 21건 통과. HWP/HWPX 글상자 초안의 선택과 캐럿, 다른 업무·원본·초안에 선택이 적용되지 않는 조건, 저장된 글상자 보기, 각주·머리말을 확인했다.
- 병합 주 셀의 같은 형식 사본 저장·재열기, 승인·취소·오래된 주소/파일, 실패 시 원본과 Undo 유지, 성공 후 한 단계 Undo를 확인했다. 이전 N045 정책과 책갈피 출시·이름 변경·삭제 승인, 질문 자료 회귀도 통과했다.
- G107 범위의 실제 Win32 메뉴, 탭, 정상/실패 저장, 같은 형식 저장, 정상 재시작 후 비어 있는 Undo 기록과 강제 종료 뒤 게시된 두 형식의 복구가 통과했다.
- 별도 도메인 32건 통과. 독립 스키마 1 호환, 다른 ID와 변조, Windows 공유 쓰기 잠금 및 동일 바이트의 다른 파일 ID 거절, 기준 바인딩·원본·기존 초안 보존, NTFS 읽기 거절 및 양형식 재열기를 확인했다. 게시 후 최종 확인 실패는 이미 바뀐 OS 파일을 되돌리는 계약과 별개다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 고정 매니페스트의 패치 254개와 체크아웃 SHA-256이 일치했다. 빌드, 로그와 폐기 프로필은 `build/rhwp-wrap/integrate-0149`에 있다. 표적 실행은 `filters.txt`의 각 필터에 `--include-ignored --test-threads=1 --nocapture`를 준다. `win32-status.log`와 `cases/<필터>/test.log`, `run-domain.ps1`과 `domain.log`에 명령·결과를 기록했다.

```powershell
$common = '--release','--offline','--locked','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path','apps/editor-native/Cargo.toml',
  '--target-dir','build/rhwp-wrap/integrate-0149/target'
& $fixedCargo build @common --lib --bins
& $fixedCargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

G107은 격리 HWND 및 문서 저장 세션을 검증했다. 설치 키트에서 수행하는 Windows Shell 선택기 검수나 설치본 N045, 실제 사용자 자료·계정·프로필, 물리 입력은 범위 밖이다.

| 로그 | SHA-256 |
| --- | --- |
| `win32-status.log` | `9499c8c412e417c998e850dba431a5ceec18d557848af595c61d2c7560aeaf51` |
| `domain.log` | `dfe31a3b8a4df29c2be485929fcbee1685d7700bbe4c0a23a8eaed1d579afc4d` |
| `release.log` | `1e8f0b7621ded76721eded0ebc52903ed563e444c72fef0cc2e9889858bab96d` |
| `cargo-all.log` | `d75dda7f24804b65edbc8b501578845e05e2b8ec0a6fa4739ec326d29bbe3948` |

정규 Windows 릴리스와 전체 Cargo 모두 종료 0이었다. 세 제품 실행 파일을 생성했다. 전체 Cargo는 58개 타깃에서 445건 통과, 실패 0건, 기본 제외 29건이다. 자식 테스트 출력을 중복 합산하지 않았다. `cargo-targets.json`에 타깃별 결과를 기록했다.
