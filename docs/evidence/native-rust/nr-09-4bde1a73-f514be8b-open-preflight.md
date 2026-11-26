# NR-09 257·256패치 휴대용 키트 73쪽 비교 준비

2026-11-27 KST. 제품 f514be8b99f6260a065b8e9a841612ccb47ae928(256패치, 2d33cc40da36477e)과 4bde1a73077857d6b1cbd5c802e2eba786611eba(257패치, ccf528d99a449241) 기준이다. ZIP과 디렉터리 키트 GUI·앱/엔진 매니페스트, 합성 입력의 지문 검사를 실행했다. 앱을 시작하거나 새 빌드·설치를 하지 않았다.

| 입력 | SHA-256 |
| --- | --- |
| f514be8b ZIP | fd2d085b869074d1df9dd225c3becd7a95400cbaba9cc297078e20db5a993283 |
| f514be8b GUI | a63d191c758ad70206761e084a27c02a1366079db06386779c5f03f2749ad77f |
| 4bde1a73 ZIP | 8b8425a13b99a3f082af0bfa51f37718670179009c8bdfb5b9bb8a926e26e6a7 |
| 4bde1a73 GUI | 9ce521b25f2aaa2bd7aa0f1a882616ca2d6fabb87aa8c876c55d612bc7c28532 |
| 기존 73쪽 HWP | b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a |
| 기존 73쪽 HWPX | 8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf |

같은 호스트에서 20차 Rust와 실제 창 검수가 모두 끝난 뒤 실행한다. 호스트 전체의 경쟁 프로세스가 0개임을 별도 조회한다. 샌드박스 자체 조회에만 의존하지 않는다. 기존 비활성 데스크톱의 폐기 Windows Known Folder가 각 표본마다 새로 제공돼야 한다. APPDATA·LOCALAPPDATA 환경 변수만 바꾸면 정규 앱의 SHGetKnownFolderPath는 바뀌지 않는다. 같은 프로필 ID를 재사용한 표본은 제외한다. 운영 계정이나 기존 사용자 데스크톱은 사용하지 않는다.

각 폐기 관측 셸에서 이 작업트리 루트로 이동한 뒤 아래 명령을 실행한다. 원하는 형식과 제품마다 새 Output 경로를 지정한다. -PreflightOnly는 파일 지문만 검증하고 GUI를 시작하지 않는다.

~~~powershell
$fixture = 'C:/Users/jjome/.codex/worktrees/79ef/jueony/build/rhwp-wrap/g127-sparse-c214161a'
$runner = 'build/nr25/nr09-4bde1a73-vs-f514be8b/open-73.ps1'
& $runner -OldKit build/nr25/release-f514be8b/kit -NewKit build/nr25/release-4bde1a73/kit -FixtureDirectory $fixture -Format hwp -Product f514be8b -Output build/nr25/nr09-4bde1a73-vs-f514be8b/pair-0-hwp-old
~~~

쌍 0은 첫 표본으로 분리한다. 쌍 1–5에서 HWP 순서를 old→new와 new→old로 교대하고 HWPX는 반대 순서로 시작한다. OS 캐시는 비우지 않는다. 시작과 관측 시점의 UTC 및 로컬 부하 기록을 호스트 관측과 시간으로 조인하고 경합이 있는 쌍은 제외한다. 구간은 프로세스 시작 직전부터 같은 PID의 정확한 문서 제목이 있는 가시 HWND를 관측할 때까지다. 그 직후 작업 세트, private bytes, 호스트 가용 메모리를 기록한다. HWND 가시성은 실제 첫 paint 완료나 정확한 첫 페이지 픽셀 표시를 증명하지 않는다. 첫 표본과 후속 쌍의 중앙값·범위는 각각 보고한다.

두 제품 사이 apps/engine 63개 파일이 달라졌고 host.rs, preview.rs, window.rs, 렌더링 및 G039 스타일 정렬 패치가 포함된다. 측정값이 달라져도 엔진 패치 단독 효과로 귀속할 수 없다. 기존 관측의 Known Folder 미확보 사례와 같은 제약을 확인해야 한다. 이번 준비에서는 유효 표본 0건이다.
