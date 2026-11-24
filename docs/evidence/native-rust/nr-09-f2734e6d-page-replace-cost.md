# NR-09 73쪽 쪽 경계 치환의 페이지 나누기 비용

기준 `f2734e6de57a2dc97aa5427df538c9be3c9c6331`. 준비 엔진 `51a97fdb577378f1`의 패치 254개 해시를 검증했다. 같은 문단의 37→38쪽 Shift 선택을 한글 한 글자로 바꾸는 HWND 표적을 사용한다. 이전 위상 계측에 실제 `paginate` 호출 시간을 추가했다. 이 시간은 삭제·삽입 레이아웃 시간에 포함되므로 더하지 않는다.

삭제와 삽입은 각각 리플로, 구역 위치 갱신, 재조판을 실행한다. 기존 배치 플래그가 생략할 수 있는 구간은 중간 페이지 나누기뿐이다. 캐럿과 표시 쪽 투영은 후속 별도 단계다. 이번 프로브는 시간 기록만 추가하며 제품 편집 경로를 바꾸지 않는다.

```powershell
$root = Join-Path (Get-Location) 'build/rhwp-wrap/nr09-reproduce'
$source = ./docs/evidence/native-rust/nr-09-f2734e6d-page-replace-probe.ps1 -Scratch $root
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --no-run --jobs 2 --manifest-path "$source/apps/editor-native/Cargo.toml" --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-window-performance,native-isolated-desktop-tests --bin jueony-editor-native native_large_document_baseline
```

기존 편집 실행기 `nr-09-1fd5fe4f-edit-run.ps1`가 요구하는 격리 경로 아래에 Cargo가 출력한 시험 실행 파일을 복사한다. 이번에는 해당 실행기의 반복 목록을 `'long'`으로 제한해 73쪽의 두 형식만 실행한다. 무시 경로의 두 독립 사본에서 계측한 소스 네 파일을 줄 끝 정규화 후 대조했다. Windows GNU Rust 1.93.1과 디버그 시험 프로필을 사용한다.

고정 기준의 첫 빌드는 E0081로 실패했다. UserStyleShortcuts와 ReadSelection이 모두 1637을 사용한다. 시험 소스에서만 ReadSelection을 미사용 1638로 옮겨 빌드했다. 이 메뉴는 쪽 경계 편집 표적에서 호출하지 않는다. 산출물은 이 우회가 있는 디버그 계측값이며, 기준 그대로의 바이너리나 최적화 전후 비교가 아니다.

## 관측 결과

오프라인 디버그 표적 빌드는 성공했다. 96 DPI, 1034×761 HWND에서 CPU 전체 사용률은 91.79%, 공용 빌드 관련 프로세스는 30→37개였다. 상위 검사는 HWP 자식의 180초 제한에 걸려 종료 코드 101을 반환했다. 완료 로그가 있는 HWP 쪽 경계 치환은 워밍업 포함 5회다. 워밍업을 뺀 4회 범위는 다음과 같다.

| 구간 | 관측 범위 |
| --- | ---: |
| 삭제 레이아웃 | 1,310–4,194 ms |
| 삭제 중 페이지 나누기 | 1,277–4,137 ms |
| 삽입 레이아웃 | 1,275–2,147 ms |
| 삽입 중 페이지 나누기 | 1,225–2,091 ms |
| 캐럿 조회 | 683–1,222 ms |
| 표시 쪽 투영 | 419–788 ms |

완료된 치환 구간에는 각각 두 번의 페이지 나누기와 한 번의 캐럿 조회가 있었다. 투영 로그는 쪽 캐시 재사용 실패를 기록했다. 부분 시도에서 치환·Undo 이후 본문과 표시 쪽을 검사했다. 전체 원본 불변 단언과 HWPX 자식 실행은 시간 제한 전에 완료되지 않았다. HWP 입력 SHA-256은 cf2bdd3e4bd29609ee671195d0fbc3b2499546f5e7ee0f66758ff5a111c3742c였다.

원시 로그는 무시 경로 build/rhwp-wrap/nr-09-task-12/b138a0c8/edit-30379b9284654c9da081b2f3df76bcf8/edit-1-long.log에 있다. SHA-256은 2bba8fec704936e161e14c19e5e5f30ff308c86119e00a60b9efc0829369b388이다. 시작 및 종료 상태는 build/rhwp-wrap/nr09-f273-run.log에 있다. 이 결과로 개선률이나 양형식 저장 바이트 동등성을 판정할 수 없어 제품 변경을 보류했다. 실제 한글 2024, 물리 IME, 외부 계정은 사용하지 않았다.
