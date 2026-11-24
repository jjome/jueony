# Windows 여섯 후보 통합 · 05f09828

기준은 `05f09828`이다. 검증 제품 트리는 `7c1b7d8194095f342288c5ebe4f561df4bf3d1c2`다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| A050 병합 주 셀 문단 교체 메뉴 | `00febdd7` | `1186d2eb` |
| G115 F3 같은 본문 시각 줄 선택 | `4e6d80ff` | `988b2a92` |
| G059 쪽 삭제 확인 메뉴 | `3e6b2cd6` | `d26edb18`, `7c1b7d81` |
| A020 점 책갈피 내부 삭제 승인 | `c1c9ea28`, `05e8ec8c` | `0e69ae80`, `4f30f1fe` |
| N015 단일 개체 선택 재시작 | `c42da901` | `6676a73b` |
| G088 바탕쪽 위치 기록·재생 메뉴 | `9ca6cafc` | `c1864a6d` |

G059 엔진 포트 이관은 중복 적용하지 않았다. 기존 `BodyPageRemovalPreview`를 새 쪽 확인 메뉴 1620에서 재사용한다. 포트는 표시 쪽 범위·문서 버전과 소유 편집기를 결합한다. 기존 빈 구역 메뉴 1593은 별도로 검증한다.

A018 책갈피 추가 1599, A019 이름 변경 1610, A050 문단 교체 1753을 등록했다. A020 Agent 삭제는 대상 탭·문서·기존 책갈피와 승인 토큰을 대조하는 내부 경로다. 출시 메뉴를 추가하지 않으며 기존 수동 책갈피 삭제와 구분된다.

## Windows 표적 결과

최종 소스의 **28개 표적 통과, 실패 0건**. HWP/HWPX에서 G059 표시 쪽과 캐럿·오래된 확인 거절, 빈 구역, A050 정확한 문단의 명시 적용·Undo·재열기, F3 같은 시각 줄과 쪽을 넘는 기존 선택, 중첩 셀 합성 자르기를 확인했다. 개체 선택은 양형식의 마지막 인라인 PNG와 파일·탭 경계를 확인했다. 복수 개체 복원은 범위 밖이다.

스키마 8 바탕쪽 기록·재생 메뉴 및 기존 직접 바탕쪽 위치, 문단 번호 복제, 단색 배경 기록이 통과했다. A018·A019 출시, A020 내부 및 기존 수동 삭제, N045와 혼합 자료, 질문 검색도 같은 바이너리에서 통과했다. 일반 Windows 릴리스는 종료 0이었다.

최종 표적 로그 `final/win32-status.log`의 SHA-256은 `f47b0ca7359de165076c03cc4e7a46b64c7046d688a052654a80e7e0d9fc549d`다. 최종 일반 빌드 `final/release.log`의 SHA-256은 `66355e9b764e0bb9107ef736360fef76f8b91068902a78f6637d9fb641b73bc5`다. G059 메뉴 적용 전의 최초 검증 로그는 최종 결과에 합산하지 않았다.

전체 오프라인 Cargo는 종료 0, **58개 타깃에서 435건 통과, 실패 0건, 기본 제외 29건**이다. 양형식의 기존 G059 쪽 삭제 포트 보호 검사도 통과했다. `cargo.log` SHA-256은 `63ecdb4aebd3456a34d7076533e8ea6df71e8c60ee77c432f0a833218e0ad347`이다.

## 재현

Windows GNU Rust 1.93.1과 LLVM-MinGW, 고정 엔진 `51a97fdb577378f1`을 사용했다. 준비 매니페스트의 254개 패치 SHA-256이 일치했다. `build/rhwp-wrap/integrate-0109`의 실행 파일과 로그를 사용한다.

```powershell
$qa = 'build/rhwp-wrap/integrate-0109/final'
$env:JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD = '1'
foreach ($filter in Get-Content "$qa/filters.txt") {
    & "$qa/editor.exe" $filter --include-ignored --test-threads=1 --nocapture
}
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

격리 앱 시험은 `native-isolated-desktop-tests,model-loopback-tests`로 빌드했다. 필터마다 새 프로세스와 폐기 프로필을 사용했다. 혼합 자료의 `JUEONY_PDFTOTEXT`는 검증한 로컬 Poppler를 사용했다. 실제 사용자 프로필·키·클립보드, 외부 모델, 물리 입력·IME 및 독립 한컴 한글은 미실행이다.
