# NR-26 4f3c55fd Windows R10 실행 회귀

고정 제품 `4f3c55fd97e8dcee1dfb147f1d4cc7c6734b7eab`, 트리 `e97a2fe33e7a3989cd7ee54e1cc89470faa18bca`. 분리 Git 아카이브 커밋 ID와 SHA-256 `65c429b8e17ad38509d7bc5cbc385b55d881f6d2cd0d30ccea89dcb4ca6c280a`를 확인했다.

기존 Windows 정규 빌드 `60bbf9906dd7527616fc995d59b880a5834b6f1b`의 영수증에서 Windows GNU 대상, 앱 Cargo.lock, 준비 엔진 `2d33cc40da36477e` 및 256개 패치 매니페스트를 대조했다. 두 기준의 엔진 패치·준비 스크립트와 Gitoxide 어댑터 소스는 동일했다. 기존 Cargo fingerprint의 의존성 지문으로 RLIB를 선택하고 직접 참조 경로의 SHA-256을 전후 대조했다. 기존 엔진·Gitoxide·레지스트리 의존성을 읽기 전용으로 사용했다.

Windows GNU Rust 1.93.1에서 새 전용 출력으로 **4f3c55fd의 rhwp-wrap, 편집기 라이브러리와 native_r10_context_boundary 테스트 EXE를 각각 다시 컴파일**했다. 일반 앱 바이너리는 링크하지 않았다. 아래 명령은 합성 임시 TEMP·AppData와 기본 R10 cfg에서 실행했다.

~~~powershell
& $testExe --list
& $testExe --nocapture --test-threads=1
~~~

**65 통과, 0 실패, 0 무시, 0 필터 제외, 종료 0**. 기존 HWP/HWPX 인용의 승인 취소·교체·연결 해제·탭/개정 변경과 정상 적용, Excel 인용의 승인 취소·동일 바이트 교체·SHA-256 변경·폴더/등록 해제 및 정상 적용을 모두 실행했다. Excel 적용에서 실제 Git 전후 기록과 Undo 검사를 통과했다. 읽기 전용 승인 경계의 취소·낡은 자료 거절과 승인한 발췌만 합성 전송 포트에 전달되는 경우도 통과했다. PDF 소유 창이나 앱 HWND, 외부 계정·서비스, 정규 설치의 실행은 미실행이다. 이전 cb2179f2의 타입 결과와 06·14의 선행 런타임은 이 결과에 합산하지 않았다.

`build/task17/4f3c55fd`의 `build-r10.ps1`과 `source.json`, `r10-run`의 명령 JSON·컴파일 로그·테스트 로그를 보관했다.

| 파일 | SHA-256 |
| --- | --- |
| native_r10_context_boundary.exe | 8a017314b7287cca65bd24dba082385ab2d51cc335d6674c18daa2869580d61c |
| run.log | 582a958db98476ed8d56c5f51f4f7159a7dcd745302d11ac867dc025b32d2fbb |
| list.log | 22af73e1b3fd015d71638f90196baed321118584118b6a255831c26488aa5337 |
| borrowed-inputs.json | 441e0492c69aacaedf6e689f84e43d251c49dbee869e78ca00c6ab385fc1d777 |

제품 소스, 공유 main·진행표·원격 및 실제 설치는 변경하지 않았다.
