# Windows 네 기능 통합 · 94c32c66

기준은 `94c32c66`이다. 제품 검증 소스는 `2c5044a832666102990d964dc93b29c012d32ef4`다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| G095 표 속성 정밀도 | `549c0958` | 기준에 포함 |
| A014 기본 문자 글머리표 | `ec9ec94c` | `6038f660` |
| N016 누름틀 선택 재시작 복원 | `bca89246`, `ce278bf6` | `7d5c8bc8`, `2c5044a8` |
| R07 자료 선택 경계 | `f028382f` | `ab498ece` |
| A019 점 책갈피 이름 내부 승인 | `4b88dd2c` | `64581b30` |

N016 전달 커밋은 근거 문서만 포함한다. 그 문서가 참조하는 코드와 시험도 적용했다. 글머리표 1592, 출시 책갈피 1599, 기존 폼·머리말·표 메뉴의 등록을 유지했다. 이름 변경은 A018 출시 메뉴와 별도로 내부 승인 경로를 사용한다.

## 표적 결과

- 새 글머리표와 기존 목록, HWP/HWPX 누름틀 선택·캐럿·탭·원본 보호, 각주·미주·머리말 재시작, 표 삭제·균등·여백·G095가 통과했다.
- 자료 선택 준비의 명시 프로필·취소·잘못된 추출기 검사, 연결 자료 갱신, 질문 검색, N045 합성 승인·거절이 통과했다. 혼합 PDF/DOCX/XLSX 시험은 `JUEONY_PDFTOTEXT` 미설정으로 환경 구성 중 종료했다. 기존 로컬 설치 경로에서 실행 파일을 찾지 못했다. 개별 DOCX·XLSX, 업무 폴더 없는 자료 및 합성 붙여넣기 승인의 추가 4건은 통과했다.
- A018 출시 메뉴·내부 승인과 A019 이름 변경의 별도 명시 승인, 양형식 사본 및 Undo가 통과했다. 기존 본문 재작성도 확인했다.
- 동일 소스로 빌드한 자료 코퍼스 6건이 통과했다. 질문 검색 Top 1은 **14/18**, 최신 판본 4/4, 이전 판본 3/3, 무답 오탐 0/4였다.

앱 표적은 **29건 통과, 환경 의존 1건 미검증**이다. `win32-status.log`, `cases/<필터>/test.log`, `supplemental/status.log` 및 `rag.log`에 결과가 있다. 일반 Windows 릴리스 빌드는 종료 0이었다. PE 문자열에서도 글머리표와 출시 책갈피, 표 행·열 삭제 문구를 확인했다.

전체 오프라인 Cargo는 종료 0, **56개 타깃에서 426건 통과, 실패 0건, 기본 제외 28건**이다.

| 로그 | SHA-256 |
| --- | --- |
| `release.log` | `fd4ec400db7da5f4cacbc2e68691350240aa9a105a0980dac492c5aceb6cff9c` |
| `cargo.log` | `855d45269cf28a2e644dde8ea19b447e96c0f51d44158b00bc476d15fe08ce6c` |
| `win32-status.log` | `e5b446b7f4f665c10c8ceffd0e270534bb81881d4c3209bea04c9387882c652e` |
| `rag.log` | `b7905991606b33b7a1f3e17f6f791f57b442b7ae5699c3f13788e8a8d9bffaed` |

## 혼합 자료 후속 검증

HEAD `99caed5a4da1ab4ca5ed08cb4fc5a60b0aa5a9dd`에서 동일 `editor.exe`를 다시 사용했다. 검증 소스 `2c5044a8`과 HEAD 사이에는 이 근거 문서만 다르다. 새 폐기 프로필과 비활성 데스크톱에서 `JUEONY_PDFTOTEXT`를 `C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap/native-cli-pdf-poppler-probe/poppler/Library/bin/pdftotext.exe`로 지정했다. `native_ranked_office_reference_dispatch --include-ignored --test-threads=1 --nocapture`는 **1건 통과, 실패 0건, 종료 0**이었다. 앞서 환경 구성에서 멈춘 PDF·DOCX·XLSX 혼합 표적까지 검증됐다.

| 파일 | SHA-256 |
| --- | --- |
| `editor.exe` | `d32a0b71831769678d774cb885e691de222134744eec6085ed71c8c913b8567a` |
| `pdftotext.exe` | `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f` |
| `mixed-office-poppler/test.log` | `c13cc34859f19887b0918ca4bddafea6b57f0e3fdb32e7679a01d9e3cef2d7ec` |

## 재현

Windows GNU Rust 1.93.1과 LLVM-MinGW, 준비 엔진 `51a97fdb577378f1`을 사용했다. 체크아웃 패치 254개의 SHA-256이 준비 매니페스트와 일치했다. `build/rhwp-wrap/integrate-2309` 아래에 캐시로 만든 시험 바이너리, 필터별 폐기 프로필과 로그를 뒀다. 앱 시험은 `native-isolated-desktop-tests,model-loopback-tests` 기능으로 빌드했다.

```powershell
$qa = 'build/rhwp-wrap/integrate-2309'
$env:JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD = '1'
foreach ($filter in Get-Content "$qa/filters.txt") {
    & "$qa/editor.exe" $filter --include-ignored --test-threads=1 --nocapture
}
& "$qa/rag-corpus.exe" --test-threads=1 --nocapture
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

실행마다 `LOCALAPPDATA`, `APPDATA`, `USERPROFILE`, `TEMP`, `TMP`에 전용 프로필과 임시 폴더를 배정했다. 실제 사용자 프로필·키·클립보드, 외부 공급자, 물리 입력·IME, 독립 한컴 한글은 미실행이다.
