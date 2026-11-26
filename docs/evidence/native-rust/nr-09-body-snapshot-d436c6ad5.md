# NR-09 작업 12 · 일반 본문 치환의 문서 스냅샷 재사용

기준 `d436c6ad571d77c339f51ce514f4b943c115e34b`. 앱의 일반 본문 치환은 Undo용 전체 문서 스냅샷을 만든 뒤 래퍼에서 실패 복구용 전체 스냅샷을 다시 만들었다. 새 래퍼 진입점은 자신이 방금 생성한 Undo 스냅샷을 실패 복구에도 사용한다. 사전에 만든 임의 체크포인트를 전달하는 API는 추가하지 않았다. 기존 텍스트 대조, 실패 복구, 권한 확인과 성공 뒤 리비전 게시는 유지한다. 변경이 있는 제어 문자 없는 단일 문단 붙여넣기는 기존에 같은 네이티브 치환을 호출하던 경우에 이 경로를 사용한다. 여러 문단·서식 붙여넣기와 공유 창은 새 경로를 사용하지 않는다.

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `2d33cc40da36477e`의 패치 256개를 확인하고 전용 오프라인 캐시를 사용했다. 입력은 기존 NR-09의 [합성 73쪽 두 형식](nr-09-296be759-kit-open.md)이다. 기본 디버그 프로필의 같은 프로세스에서 독립적으로 연 같은 입력 두 개에 기준(Undo 체크포인트 + 일반 래퍼 치환)과 후보(기록용 치환)를 한 쌍씩, 기준 먼저 적용했다. 한 쪽 대조는 삽입, 73쪽은 37쪽의 동일 문단 문자 치환이다. 계수는 치환 호출 중 성공한 Rust 할당·재할당 요청 바이트의 합이다. 프로세스 피크 메모리와 구분한다. CPU 부하와 파일 캐시를 통제하지 않아 원시 시간은 로그에만 보관했다.

| 입력 | 기준 할당 바이트 | 후보 할당 바이트 | 감소 바이트 | 편집 저장 바이트 |
| --- | ---: | ---: | ---: | ---: |
| 1쪽 HWP | 193509 | 154274 | 39235 | 13312 |
| 1쪽 HWPX | 164150 | 136938 | 27212 | 8136 |
| 73쪽 HWP | 11634366 | 11234814 | 399552 | 17408 |
| 73쪽 HWPX | 10524916 | 10206541 | 318375 | 10593 |

모든 비교에서 캐럿, 해당 쪽의 조판 투영과 전체 쪽 수, 재열기 본문 및 편집 저장 바이트가 동일했다. Undo/Redo와 잘못된 범위 거절도 비교했다. 실제 데스크톱·OS 클립보드·전체 앱 링크는 사용하지 않았다.

```powershell
$fixture = Join-Path (Get-Location) 'build/rhwp-wrap/g127-sparse-c214161a'
$env:JUEONY_SNAPSHOT_SYNTHETIC_HWP = Join-Path $fixture '73-pages-hwp.hwp'
$env:JUEONY_SNAPSHOT_SYNTHETIC_HWPX = Join-Path $fixture '73-pages-hwpx.hwpx'
cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --test body_recorded_snapshot --offline --locked -j 1 -- --nocapture --test-threads=1
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --offline --locked -j 1 body_paste::tests -- --nocapture --test-threads=1
```

래퍼 표적 1건 통과, 종료 코드 0. 래퍼 로컬 로그 `build/nr17-restart-2e837f77/nr09-body-snapshot-wrapper.log` SHA-256 `80b0d11c176935ebcc4d5f5b91c978d494189f776e5b4acefa43bfefd15755a3`.

앱 라이브러리 표적 3건 통과, 종료 코드 0. 단일 문단 역방향 붙여넣기에서 제어 문자 거절, 동일 텍스트 유지, 캐럿과 단일 Undo/Redo를 두 형식으로 확인했다. 기존 다문단 Undo/Redo 및 본문 강조·읽기 시험도 통과했다. 시험 이후 합성 원본 두 개의 SHA-256은 시작 기록 및 위 입력 근거와 동일했다. 앱 로컬 로그 `build/nr17-restart-2e837f77/nr09-body-snapshot-service.log` SHA-256 `f2aa12805a8ea5c8d595a20b95b96c458300ded8b693991454d29bc6efde90be`.
