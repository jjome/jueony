# NR-26 8390895be Windows 통합 후속 검수

제품 8390895be8a2cb1ae6f4980a1035227191140029, 트리 abcdda1d381afa2992b0086c64d2dd86b054b921, 소스 아카이브 SHA-256 1c4c80fd6d347e7b90f04a6b660624c0827a2816bcddcabc0db5fee311f103b7. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 77c7ddd3eac6aaf133cd453567d3cfd0f181cdd0be533e0a2952c1cf41c19b3a |
| --test native_r10_context_boundary | 0 | 17d8e736b0a21cb8ad3f59694ccbb5541f7dfef549287e3acde1c883210a7bb1 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | cb9845a0b6d6225eaaad5705763a5f4bfa86c48cc67de4ee515d9b96f8263e35 |

메뉴 ID 274개가 고유하며 1831·1832·1828·1830의 디스패치를 확인했다. 정적 메뉴 로그 SHA-256 7b9d3992c9cc0151d35268dbd7db46a4e48d4a28147189261eb9b2b5110f22cb.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | 71/0/0 | 9d201c76910600240b3eaea41c3a4d5726a814604a8e4168eb03d6cde5714a58 |
| 로컬 행·열 매크로 | 3/0/0 | 1318f922ad3f7a4fb0c55a2a54530e4901c518cbb5febdc42a386df7a83188a3 |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| N005 HWP 1×2 | 0 | acdbd1f182b3c260c57ff6a150b46d4e3cab49598f3e124242513c6b80767987 |
| N005 HWPX 1831 2×3 | 0 | 0a1c424ba03965e731ebd4b0a99e75fdd74fd6ff9bade968e9713b7fef38567c |
| N005 HWPX 1831 3×2 | 0 | 727858a0caf6226931597304e2cd4b500da3e67861f3656cf7bddf6625e47b33 |
| N005 HWPX 1831 3×3 | 0 | e15be53feefb6bb0442575c05575e14b3d65a0e58746eba4379e08c7749b476c |
| N006 1832 중첩 위쪽 캡션 승인 | 0 | b6c74af457b6641c91e16e8dc3fad50f0b1d152700844b987b9f27c040ea84ee |
| G014 작업공간 창 재열기 | 0 | fbf9181a5c13257ea774d4d35d786e8ffb17de2d1b11028f3fd63ab3bfa493ec |
| N030 1828·1830 주소 및 문단 승인 경계 | 0 | b5c2d2487d99a7a8234bad8172766cc1f0c73274fa4f0b49fc1f4033a3119cc7 |
| N030 늦은 변경과 읽기 권한 철회 | 0 | 12d6ae081a268647cf300556a73b29b27a14f8a2442255527402f43082b0feb3 |
| N030 현재 구역 본문 주소 | 0 | 3a293f86c3109d4ce1a769b225f23cc90da535eaf01730869ccd8587c167eafc |
| N014 빈 마지막 문단 캐럿 | 0 | 97c63d0191a4bdbbca95d64a71e00568447a1250a140ac34f2ee216e769bc186 |
| G088 AI 줄 번호 | 0 | 9e66dd243b43e95c640587e78d0ce08a953a911bc6a62cbc805817599f3b363d |
| G088 AI 고정 단 | 0 | 326e095d76d75273a2b5b87bdae3e700e041c0eeb634308698e296a763319f7d |
| Win32 메뉴 ID 디코딩 | 0 | 4613ce661ecd1aa9d72a0af967739b1d59f08c9cbc0a0987a2ee321a28b98071 |

이 기준에서 실제 실행한 고유 시험은 87 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

실행 파일 SHA-256은 native_r10_context_boundary.exe 943977fc7281b9ebde5d523c2678a10a1ddab833fbad19eb2b2d6b29494fb6f1, isolated-app-tests.exe e15ee77cef908632daebd310305f30661af5c6998304d912318560edfaf61023이다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 메타데이터 3 GiB, 시험 EXE 링크 3.8 GiB 기준을 충족해 시작한 단계는 check 3.953 GiB, check-r10 3.195 GiB, check-isolated 3.052 GiB, r10 4.392 GiB, isolated-app 4.021 GiB이다. 전체 측정은 compile-gate.jsonl에 있다.

동일 제품 휴대용 키트 영수증 SHA-256 e87cd7d9d6f5eecc1d8fbf0373a0c9b9e3a581a6dbf3e3a8e2c60e888a875e51를 제품 전체 SHA, 준비 엔진·잠금 파일과 대조한 뒤에만 검수를 시작했다. 이전 스냅샷의 113건은 집계에서 제외했다. 제품 설치·전체 릴리스 링크, 실제 계정·프로필·장치, 한글 2024, PDF CLI·픽셀 시험은 미실행이다.

명령·지문·종료 코드는 build/task17/8390895be의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. gated-windows-verification.ps1과 run-approved-hwnd.ps1로 재현한다.
