# G127 73쪽 PDF 저장 단계 계측

기준은 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`다. 공식 준비 엔진 `14adbbf83c779371`의 현재 패치 이름·SHA-256 255개를 검증했다. 준비 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다. 캐시를 제공한 기존 Windows 오프라인 빌드의 준비 매니페스트 지문도 같다. Rust 1.93.1 및 llvm-mingw 20261117에서 기존 디버그 rlib와 지문으로 확인한 의존성을 읽기 전용 링크했다. 현재 기준의 화면 배치·PDF 저장·WinRT 래스터 소스 복사본에 타이머만 삽입했다. 앱 전체 빌드 및 물리 출력은 수행하지 않았다.

동일 73쪽 합성 HWP/HWPX를 다시 만들고 각 형식의 원본 쪽 PDF를 1회 준비했다. 2쪽·4쪽 모드 저장은 각각 별도 프로세스의 단일 관측이다. WinRT 로드와 각 원본 쪽의 래스터(가져오기·렌더·디코딩·닫기), BGRX→RGB 변환, 무손실 DEFLATE, 실제 새 파일 쓰기와 검증을 분리했다. 한 시트의 래스터 비용은 해당 슬롯의 1–4개 원본 쪽 래스터 시간 합이다. 파일 쓰기 측정은 실제 저장 및 기존 저장 경계의 검증을 포함한다. PDF 내부 조립과 타이머·로그 비용은 별도 구간으로 재지 않는다.

```powershell
./docs/evidence/native-rust/nr-19-g127-phase-build.ps1 -CachedTarget $existingLockedDebugTarget -OriginalWorkspace $preparedWorkspace
./docs/evidence/native-rust/nr-19-g127-long-run.ps1 -Binary build/rhwp-wrap/g127-phases/phases.exe -Output build/rhwp-wrap/g127-phases/verify -PhaseProbe
./docs/evidence/native-rust/nr-19-g127-phase-summary.ps1 -Directory build/rhwp-wrap/g127-phases/verify
```

빌드 스크립트는 기존 G127 호환 캐시의 `libjueony_editor_native-4ea91d0291505687.rlib`를 사용한다. PowerShell 7과 신규 합성 출력 디렉터리가 필요하다. 각 저장의 원시 단계는 `73-<형식>-<모드>.err`에 있고 벽시계·부하는 실행기의 표준 출력에 있다.

## 실행 결과

원본 준비와 네 사본 저장이 모두 종료 코드 0이었다. 원본 쪽 PDF 준비는 HWP 62.223초, HWPX 60.651초였다. 준비 프로세스 전체 CPU는 각각 98.54%, 86.15%였다.

| 형식·모드 | CPU · 빌드 시작→종료 | 저장 전체 초 | WinRT 로드 ms | 래스터 합계 초 | 시트 래스터 p50 / p95 ms | RGB 변환 초 | DEFLATE 초 | 파일 쓰기·검증 ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HWP 4-up | 94.86% · 12→14 | 90.590 | 85.02 | 12.933 | 673.33 / 1096.44 | 42.354 | 31.306 | 65.57 |
| HWPX 2-up | 93.86% · 14→14 | 104.873 | 27.77 | 16.874 | 414.26 / 785.21 | 45.111 | 33.866 | 52.77 |
| HWP 2-up | 99.35% · 14→14 | 120.875 | 189.91 | 21.710 | 562.63 / 909.11 | 54.158 | 40.544 | 43.31 |
| HWPX 4-up | 89.55% · 14→8 | 99.123 | 95.82 | 13.632 | 700.19 / 1088.85 | 43.077 | 32.701 | 759.29 |

RGB 변환과 압축이 관측된 디버그 저장 시간의 약 75–81%였다. 네 실행은 원본 쪽 인덱스 0–72를 순서대로 각각 한 번만 래스터화했다. 따라서 단일 내보내기 내부에는 제거할 반복 래스터가 관측되지 않았다. 미리보기의 1개 표시 시트를 다시 쓰려면 동일 PDF·페이지 인덱스·192 DPI가 모두 맞아야 하며 그 절약 범위는 표시 시트 하나다. 현재 부하와 디버그 계측만으로 사용자 성능 개선을 확정할 수 없어 제품 경로를 수정하지 않았다.

Poppler에서 사본 4개 모두 A4 세로, 2쪽 모드 37장 및 4쪽 모드 19장임을 확인했다. 이전 192 DPI 시험의 출력 SHA-256과 정확히 일치했다. 2쪽 사본은 2,361,871B, 4쪽 사본은 2,357,165B다. 4쪽 모드 마지막 시트의 073과 빈 세 칸을 렌더로 확인했다. 원본, 원본 쪽 PDF와 기존 저장본은 쓰기 보호 검사를 통과했다. D2Coding 경고가 있었고 전체 글꼴 품질·무경합 릴리스·물리 출력은 미검증이다.

| 산출물 | SHA-256 |
| --- | --- |
| 준비 HWP | `b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a` |
| 준비 HWPX | `8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf` |
| 원본 쪽 PDF, 두 형식 동일 | `450cdb7ebb828e8b44a88ee0f340f271b016043b47dcb085754b3cb618f6b846` |
| 2-up PDF, 두 형식 동일 | `d36085d34f5cfac5b5538253018b2fd64106598be707c7a768081fbb10e99bfc` |
| 4-up PDF, 두 형식 동일 | `59158d9a05a0641268acd47b389c076d19c01a5c388995259e46e4815b92925b` |
| 읽기 전용 rlib | `3b7c7a214a7b896ed56e0d79f649aa0edbbc8d27ddec12f2f9dbaa385db0b1a3` |
| `build/rhwp-wrap/g127-phases/phases.exe` | `5ba8c6dc70649dd36041f5e6f675422afb708093251ec2b0ef02505220795f53` |
| `build/rhwp-wrap/g127-phases/top.log` | `ecb50d57e984cab2e50fc0628faad9c7094afd4745187709430ff8a2a17425a5` |
