# ff73356a 네 후보 통합 검증

검증한 제품 커밋은 `a426cf75e631be34818ea82c9979c0b322a88406`이다. `ff73356a`에 본문 모양 복사, 참고자료 승인 경계, 글자 스타일 UI, 질문 검색을 각각 이식했다. 승인 컨트롤러 구현 `55f9fe7c`와 글자 스타일 포트 `bc06c8e1`도 포함했다.

## 메뉴 및 실제 Windows 경로

셀 크기 1573과 바탕쪽 위치 1574를 보존했다. 글자 스타일은 1575, 본문 모양 캡처와 적용은 1741·1742로 실제 메뉴에서 디스패치됐다.

고정 엔진의 패치 SHA-256 254개를 대조했다. Windows GNU Rust 1.93.1에서 `native-isolated-desktop-tests,model-loopback-tests`를 켜고, 분리된 프로필과 비활성 데스크톱에서 표적 필터 18개를 실행했다. 모두 통과했다.

- 본문 모양과 저장된 글자 스타일의 역선택, 다른 문서·변경된 선택 거절, 한 번의 Undo 및 HWP·HWPX 재열기를 확인했다. 모양 복사는 F3 선택, 취소, UTF-8 경계 및 단일 Redo도 확인했다.
- HWP·HWPX·TXT·MD 임시 첨부에서 정확 문자열과 질문 경로를 각각 실행했다. 승인한 발췌만 로컬 루프백으로 전달됐다. 원본 교체, 업무·채팅 변경 시 전송 작업자가 시작되지 않았다. 연결 원본 교체 거절도 별도 검사했다.
- 실제 PDF·DOCX·XLSX 선택·검토 모달, 혼합 Office 판본 충돌과 근거 부족, 합성 N045 허용·차단 및 현재 탭·문서 보호가 통과했다. PDF는 지문을 검증한 기존 로컬 Poppler와 합성 픽스처를 사용했다.

## N033 고정 코퍼스

16개 논리 문서, 21개 실제 파일, 질문 22개를 유지했다. 코퍼스와 판본 검증 3개가 통과했다. 정답 가능 질문의 Top 1은 정확 문자열 0/18, 질문 검색 10/18이었다. 질문 검색에서 기대 문서가 나온 경우는 15/18, 기대 근거가 모두 나온 경우는 11/18이었다. 최신본 질문의 Top 1은 1/4이고 무답 질문의 발췌 반환은 1/4였다. 해당 오탐은 현재 업무의 자료였다. 서로 다른 업무·채팅의 선택 세션 재사용은 거절됐으며, 검색 결과가 전송 승인을 대신하지 않는다.

로그는 작업 트리의 무시 경로 `build/rhwp-wrap/four-way/`에 있다. 재현 스크립트는 `build-final.ps1`, `run-win32.ps1`이며, 결과는 `win32-status.log`, 필터별 로그, `n033-corpus.log`에 기록됐다. 실제 계정·키·외부 전송, 물리 IME와 한컴 한글 직접 비교는 미실행이다.

## 일반 릴리스와 전체 오프라인 Cargo

기본 기능 Windows GNU 릴리스 빌드는 종료 코드 0이었다. 전체 앱 테스트의 첫 시도는 별도 PDF 통합 테스트 실행 파일이 공용 승인 모듈을 등록하지 않아 컴파일에 실패했다. `5469218a`에서 테스트 모듈 등록을 추가한 뒤 편집기 전체를 다시 실행해 **409 통과, 0 실패, 27 기본 무시**를 확인했다. 엔진 래퍼 전체는 **127 통과, 0 실패, 0 무시**였다.

```powershell
$common = '--release','--locked','--offline','--jobs','3','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/four-way/cargo-target'
cargo build @common --manifest-path apps/editor-native/Cargo.toml
cargo test @common --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml -- --test-threads=1
```

분리된 Cargo 홈·타깃·임시 프로필을 사용했다. 로그는 `cargo-release.log`, `cargo-full.log`(첫 실행), `cargo-full-final.log`, `cargo-wrapper.log`, `cargo-status.log`다. 독립 PDF GUI 테스트는 기본 무시 상태로 유지했고, 앱의 실제 PDF 승인 모달은 격리 Win32 표적 검사에서 실행했다.
