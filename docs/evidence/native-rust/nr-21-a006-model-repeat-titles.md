# NR-12/21 A006 Win32 제목행 반복 변경 승인

기준 `16245aede23a635582a907cf3a4fa2171184947e`. 메뉴 1661을 추가했다. 기존 1653–1660, 1702, 1801–1803 및 일반 표 메뉴의 번호와 항목을 유지했다.

기존 A006 내부 포트가 행 단위로 나뉘고 연속 제목행이 1~2개인 평면 표의 반복 플래그만 바꾼다. 작업 시점의 탭, 리비전, 셀과 캐럿, 대상 페이지, 형식, 파일 바인딩과 기존 페이지 나눔 설정을 로컬에 보관한다. 전송 직전과 편집 승인 직전에는 기존 봉인으로 이 조건을 확인하고, 적용 직전에도 다시 확인한다. 확인창에는 페이지·셀과 전후 반복 상태를 표시한다. N045 승인 및 기관 정책 확인 후 고정 지시와 `toggle_table_header_repeat`의 단일 슬롯 0 스키마를 사용한다. 파일 정보, 주소, 원문, 반복 방향은 요청에 포함하지 않는다.

## 재현

Windows GNU, 공식 256패치 `2d33cc40da36477e`, 오프라인 캐시. 오래된 래퍼 rlib는 기준에 새로 포함된 셀 필드·구역 API가 없어 사용할 수 없었다. 기존 엔진 바이너리에 기준의 래퍼 소스만 다시 컴파일해 의존 라이브러리를 준비했다. 작업트리의 무시 경로 아래 PowerShell 스크립트가 정확한 캐시 및 플래그를 기록한다.

```powershell
& build/rhwp-wrap/g098/run-a006-model-verified.ps1
```

첫 재현 준비 시 `run-a006-model-final.ps1`의 앞부분으로 같은 엔진에 래퍼와 테스트용 앱 라이브러리를 만든다. 검증 스크립트는 두 라이브러리를 재사용하고, 일반 라이브러리와 바이너리의 메타데이터는 시험 기능 플래그 없이 확인한다.

고정 엔진을 준비한 다른 작업트리에서는 아래 Cargo 표적으로 같은 경계를 다시 검사할 수 있다. 아래 Cargo 명령 자체의 실행 결과는 이 기록에 포함하지 않는다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/a006-check --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests a006 -- --test-threads=1
cargo check --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/a006-check --bin jueony-editor-native
```

## 결과

- 최종 소스의 격리 HWND 1661/WinHTTP 모의 요청 1건이 통과했다. HWP/HWPX 각각 켜기·끄기, N045 취소와 기관 정책 거절, 추가 인자·중복 호출 거절, 응답 전 선택 변경·동일 바이트의 다른 파일로 교체, 적용 전 탭 변경을 포함했다. 같은 형식 사본을 재열어 두 쪽과 둘째 쪽 제목 반복, 후속 셀 내용, 반복 옵션을 비교했다. 원본 바이트와 Undo 한 번도 확인했다. `a006-model-verified.log`.
- 기존 내부 A006 세 표적과 R10 56건이 통과했다. `a006-model-retry.log`. 최종 소스의 메뉴 ID 단위 검사와 일반 라이브러리·바이너리 메타데이터도 통과했다. R10 출력이 앞선 실행에서 열려 있어 두 번째 링크에서 파일 쓰기가 거절됐고, 독립 이름으로 다시 링크한 뒤 exact R10 수명 표적이 통과했다. `a006-model-r10-only.log`.
- 확인된 범위는 합성 문서 및 폐기용 프로필이다. 실제 공급자, 일반 설치본, 한글 2024, 전체 Cargo는 미실행이다.
