# NR-09 · 73쪽 포터블 열기 교대 검수 준비

최신 `e2b459cd68488a51a8bff8bb4913735adf2385f9`와 이전 포터블 `4bde1a73077857d6b1cbd5c802e2eba786611eba`를 비교한다. 두 ZIP을 검증한 뒤 전용 작업트리의 `build/nr25/nr09-portable-e2b459cd/<제품>`에 풀었다. 양쪽 엔진은 준비 ID `ccf528d99a449241`, 257패치이며 ZIP 안 엔진 매니페스트 SHA-256은 `d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293`로 일치했다.

| 제품 | ZIP SHA-256 | GUI SHA-256 |
| --- | --- | --- |
| 4bde1a73 | 8b8425a13b99a3f082af0bfa51f37718670179009c8bdfb5b9bb8a926e26e6a7 | 9ce521b25f2aaa2bd7aa0f1a882616ca2d6fabb87aa8c876c55d612bc7c28532 |
| e2b459cd (77,536,145바이트) | e2c3394946669c297b74dfffe7bd8f989a5ebf830fa12371ad15229d8acc3703 | 0152303dc587d24f1fbc6abe7fe2227b2d592c93cc05d3e359c79aa45c5b33ed |

기존 합성 HWP/HWPX의 SHA-256은 각각 `b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a`, `8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf`다. 기존 실행기에 제품 지문 프리셋을 추가했다. `-FingerprintsOnly`로 추출본의 GUI·패키지·엔진 매니페스트와 합성 원본을 다시 검증했다. 로그 `build/nr25/nr09-portable-e2b459cd/fingerprints.json` SHA-256은 `d0e5198542928f7494e4bbcdd4b4c7b27f55d404fb83e72ff958cb9066b7a8bb`다.

핵심 지표는 **프로세스 시작 직전부터 같은 PID의 정확한 문서 제목 HWND 관측까지의 지연**이다. 캐럿 반응과 첫 실제 페인트에는 별도 관측기가 필요하다. 기존 256패치 키트의 실측은 실행 경계와 부하 기준을 재사용하는 근거로 삼는다. 기존 수치를 이번 257패치 쌍의 기준값으로 합산하지 않는다. [기존 실측](nr-09-a3b1c564-gated-open-results.md)

컴파일 종료와 측정 슬롯을 확인한 뒤, 빈 폐기 Known Folder를 가진 격리 셸에서 다음 명령을 실행한다. 기존 `Start-TestProcess` 및 정상 종료 검사를 그대로 쓴다. `-PreflightOnly`는 앱 실행 없이 폐기 프로필 가드와 부하를 확인할 때 사용한다.

```powershell
$out = 'build/nr25/nr09-portable-e2b459cd'
& ./docs/evidence/native-rust/nr-09-installed-open-73.ps1 -PortableE2b459cd `
  -OldKit "$out/4bde1a73" -NewKit "$out/e2b459cd" `
  -FixtureDirectory build/rhwp-wrap/g127-sparse-c214161a -Output "$out/opens-01"
```

호스트 전체에서 컴파일·링크 0개를 연속 두 표본으로 확인하고 시작한다. CPU 35% 이하, 가용 메모리 2GiB 이상을 유지하고 호스트 관측을 `startedUtc`·`observedUtc`와 대조한다. 양형식에서 첫 제품을 반대로 배치하고 이후 쌍마다 제품 순서를 바꾼다. 쌍 0은 첫 관측으로 별도 보관한다. OS 캐시를 비우지 않으며 쌍 1–5의 웜 p50·범위는 양쪽 실행이 정상 종료하고 부하·원본 가드를 모두 통과한 완전한 쌍만 집계한다. 제품 실행마다 새 프로세스를 사용하고, 이전 CLI/PDF 출력과 실행 로그를 읽지 않는 새 출력 폴더를 사용한다.

이번에는 양형식 유효 표본 0쌍이다. #17 컴파일 중에는 앱, 실측, 신규 링크 및 설치를 시작하지 않았다. 폐기 Known Folder 가드와 실제 앱 종료는 다음 측정 슬롯에서 확인한다.
