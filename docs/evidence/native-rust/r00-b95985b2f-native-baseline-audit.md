# R00 / NR-01·NR-09·NR-26 네이티브 기준 고정 감사

감사 기준 b95985b2f45d24ab33436ba6c7df8cc1e66a6674, 트리 d99b821ad45d4fefc00aefc4ad63dbf807fd6386. **현재 네이티브 기준의 판정은 부분(PARTIAL)**이다. 이 커밋의 기존 체크리스트 R00은 DONE이며 1386cd4 기반 웹 리팩터링 실행 묶음과 합성 v1 복원에 근거한다. 네이티브 이관표의 R00은 별도로 PARTIAL이다. R00 완료 조건은 소스·번들 지문, 업무/설정/문서 사본, 회귀 시나리오와 known defects를 고정하고 원본 프로필 변경 없이 열기·편집·저장·Undo·복구·Agent를 기록하는 것이다. [원래 작업 조건](../../refactor-work-plan.csv) · [웹 기준 결과](../../32-modular-refactor-result.md) · [네이티브 이관표](../../native-rust-migration.csv)

| 제품 기준·실행 방식 | 기존 검증으로 고정된 범위 | 해당 실행의 경계 |
| --- | --- | --- |
| 8db0b589362496b9eae97a7b0ee965a94c011db1, Windows GNU 정규 빌드·폐기 게시 | 같은 키트 CLI로 HWP/HWPX 각 1쪽 열기, HWP PDF 내보내기, 합성 업무 2개 가져오기와 메시지·역할·원본·분리 프로필 보존. 게시 16개와 ZIP 19개 SHA 대조 | GUI는 링크만 했다. HWP/HWPX 편집·동형식 저장·Undo, 초안 복구, 보기/설정 재실행 및 Agent 실행/기록은 이 키트에서 미실행. 업무 가져오기는 초안 복구나 Agent 실행을 증명하지 않는다. [빌드·실행과 재현](nr-25-8db0b5893-windows-kit.md) |
| 97995e0cba72c704dedbed7620791b698c6dd68d, 별도 Windows GNU 격리 EXE, 같은 256패치 | G098 양형식 세로 병합 행 편집·동형식 저장 재열기·Undo/Redo, 각주 선택 재시작, 탭 문서 격리 등 실행 표적 9건 통과. 격리 EXE SHA-256 f02953d9b13de3de50aaffeaa22dfde7c8416833801ca677011d494339d945a4 | 이 실행의 R10은 타입 검사다. 각주 보기 선택 복원과 자동 저장 초안 복구는 다른 경로다. [표적·출력 SHA와 실행 경로](nr-26-97995e0cb-windows-integration.md) |
| 4f3c55fd97e8dcee1dfb147f1d4cc7c6734b7eab, 별도 R10 시험 EXE, 같은 256패치 | 65건 통과. 승인·취소·인용 변경·적용, Excel 인용 편집의 실제 Git 전후 기록·Undo 및 합성 전송 포트를 확인했다. R10 EXE SHA-256 8a017314b7287cca65bd24dba082385ab2d51cc335d6674c18daa2869580d61c | 정규 GUI와 설치의 실제 Agent 기록 재시작 검수는 별도다. [호출·로그 및 지문](nr-26-4f3c55fd-windows-r10-runtime.md) |
| a9741abaf109d03f29804e6949d8295a74478a87 및 18b7adbdb3f59aaf54075e89f1d0863ae8ce8844, 서로 다른 이전 Win32 하니스 | a9741aba의 HWP/HWPX Shell 저장·강제 종료 복구·별도 재시작·원본 보호, 18b7adbd의 v3와 동반 선택·업무 왕복은 각 기준에서 통과 | 엔진도 각각 51a97fdb577378f1과 14adbbf83c779371이다. 시험 전용 HWND/콜백과 초기 타이머 조건을 최신 정규 EXE에 승계하지 않는다. [파일·복구 로그](nr-25-g107-a9741aba.md) · [업무 전환 복구](nr-18-g091-18b7adbd-workspace-round-trip.md) |

## 현 보유 산출물 재대조

전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony의 build/nr25/release-8db0b5893에서 확인했다. HWP/HWPX fixture는 8db0b5893과 b95985b2f 사이 Git diff가 비었다. 반면 두 기준의 apps/editor-native, engine/rhwp-wrap, 준비 엔진 검사 스크립트에는 변경이 있다. 원시 97995e0cb 결과 디렉터리도 별도 21d7 worktree 아래 확인했다. 감사 중 실행이나 링크는 추가하지 않았다.

| 파일 | SHA-256 |
| --- | --- |
| receipt.json | c449c8c3ebbcd971ef00dd1eb6365162e9ef57fcaa45167864e72b16a8490a44 |
| release.log | e765c70fdb683166f38c62a34bc286298aacb80cae0479fe63dcf8a61b82666d |
| sample.pdf | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| package.json | e457dc9a45801a2c45fea8c7390779dafab03388af78b983000394335864fccf |
| engine-source.json | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| Cargo.lock | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| jueony-editor-native.exe | 5e0e3b90ac852baf9d51e2e6dca7d590a40fa0c0aaac97555592dc8d5957a78a |
| jueony-doc.exe | e4c44575719ba6087f8b2b5f4234c489716077df18d74196c7bd9df2eb6a1baa |
| jueony-workspace.exe | 37c61618047a8cd6bab0984af4062d773625e7d1a3d5ccba3ad21b270d84c148 |
| win32-input-field.hwp | 01fa85048a4095d8e62c82d70085a5d1e986186c06fa115199b156fdf73e79ee |
| win32-input-field.hwpx | ed745c53062ea830f0c2468f0c1689638b671be0015314ee968d446cf3beec32 |

## 알려진 문제와 재현에 필요한 경계

- PDF 이모지 겹침은 기존 결함이다. 8db0b5893 출력 PDF가 이전 겹침 표본과 동일 SHA이고, 최근 키트는 A4 쪽 구조만 검수했다. 당시 시각 결과를 b95985b2f 실행으로 간주하지 않는다. D2Coding 부재 경고는 실행 환경 관측이다. [기존 360dpi 근거](nr-07-5cb9f9253-pdf-emoji-overlap.md)
- 5fc25ea0 정규 설치본의 폐기 Known Folder에서는 자동복구가 게시되지 않았다. 별도 대조의 MoveFileExW 오류 5와 제품 미게시를 기록했으며 제품 내부 OS 오류 코드는 계측하지 않았다. 같은 환경 제약이 해소된 폐기 프로필과 권한이 최신 정규 복구 재현에 필요하다. [기존 실패 기록](nr-25-5fc25ea0-installed-g091-timer.md)
- b95985b2f의 신규 회귀 여부는 이번 정적 감사로 판정할 수 없다. 해당 기준의 매니페스트·실행기·합성 입력과 폐기 업무/보기 설정의 전후 스냅샷을 한 묶음으로 고정해야 한다. 정확 소스의 양형식 열기→편집→동형식 저장/재열기→Undo, 타이머 게시→별도 프로세스 복구, 합성 Agent 승인·취소·적용과 남는 업무/채팅 및 Git 기록을 각각 관측한다. 기존 정규/격리 명령의 차이와 알려진 결함의 재현 여부를 같은 결과에 기록하면 완료 여부를 다시 판정할 수 있다. 실제 프로필과 외부 공급자 없이 실행 가능한 경계다.
