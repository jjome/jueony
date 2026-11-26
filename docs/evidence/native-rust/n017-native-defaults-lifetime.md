# N017 네이티브 환경 기본값과 저장 수명

기준 `b52b406910730a201696f0e929219dbcd369de65`. 기존 브라우저 N017은 정확한 origin·profile의 읽기 전용 포트에서 stable 8개 키를 한 번 읽고 typed gate를 거쳐 메모리에서만 활성화한다. 알 수 없는 키·범위 불일치·시작 실패는 차단한다. Rust는 브라우저 스냅샷을 읽지 않고 확인된 로컬 앱 데이터 아래 프로필 저장소를 연다.

| 기존 키 | Rust 소스 대조 |
| --- | --- |
| `rhwp-settings` | 네이티브 자동 복구는 독립 동작과 고정 quiet/retry 간격을 사용한다. 브라우저 RecoverySettings 키와 동등한 설정 대응은 이번 조사에서 확인하지 못했다. |
| `jueony-document-defaults` | 프로필의 `new-document-defaults.json` 스키마 1에 용지와 7개 글꼴 ID를 저장한다. 같은 프로필의 업무가 공유한다. 제목 없는 새 문서 생성 시 다시 읽으며 기존 문서 열기에는 적용하지 않는다. 파일 부재는 엔진 기본값, 읽기·검증 오류는 새 탭 생성 거절이다. |
| `jueony-editor-chrome-v1` | `view-preferences.json`의 시작 배율이 부분 대응한다. 지정 배율 15–300%, 전체·폭 맞춤·실제 크기를 지원한다. 현재 HWND의 시작 보기와 현재 보기 값은 메모리에 분리된다. 시작 읽기 실패는 전체 맞춤으로 돌아간다. 이 대응은 패널 전반의 동등성을 포함하지 않는다. |
| `jueony-style-panel` | 스타일 갤러리와 사용자 스타일 단축키 저장은 있으나 이 보기 표시 플래그의 대응은 확인하지 못했다. |
| `jueony-recent-fonts-v1` | `recent-fonts.json`은 프로필 범위다. 별도 `representative-fonts.json`에는 언어별 7개 글꼴 이름을 보관한다. 명시 적용 시 현재 문서의 이름을 유일하게 해석하고, 버전 또는 저장된 스냅샷이 달라졌으면 적용을 거절한다. |
| `jueony-calendar-format` / `jueony-common-snippets` | 날짜 계산 등의 개별 기능을 설정값 지속과 구분했다. 두 설정의 대응 저장 경로 및 희소 키의 실제 기본값은 미측정이다. |
| `jueony-document-view-journal-v1` | 프로필 아래 업무 ID와 정규 문서 경로의 해시로 파일을 분리한다. 문서 보기의 배율·스크롤·선택은 파일 바이트와 별도의 스냅샷이다. |

## 검증 상태

제품 코드는 변경하지 않았다. 기존 양형식 새 문서 검사는 같은 합성 프로필의 두 업무에서 용지·7개 글꼴, 기존 더티 탭·복구·HWP/HWPX 원본, 새 HWND 재생성을 대조한다. 여기에 미래 스키마의 새 탭 거절·현재 리비전 및 설정 바이트 보존, 별도 합성 프로필의 엔진 기본 용지를 추가했다.

```powershell
& ./build/n017/build.ps1
& ./build/n017/editor.exe new_document_defaults_leave_open_dirty startup_view_modes_preserve_open_tabs representative_fonts_win32 --test-threads=1 --nocapture
```

준비 엔진 `2d33cc40da36477e` 256패치와 기존 GNU 오프라인 캐시로 네이티브 앱 라이브러리 컴파일이 완료됐다. `build/n017/build.log`의 링크 시작 전 가용 메모리가 1,574,908 KiB여서 3 GiB 기준에 따라 스크립트가 75로 종료했다. 이 기준에서 새 HWND, 시작 보기의 자식 프로세스 재실행 및 대표 글꼴의 동적 결과는 **NOT_RUN**이다. 외부 한글 소프트웨어·운영 설정·WebView 원본은 사용하지 않았다.
