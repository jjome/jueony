# NR-26 81d2abc5 중첩 셀과 메모리 인쇄

작업 17 · R15 · 2026-11-24 · Windows x64 GNU · Rust 1.93.1

기준은 `81d2abc5fa886362090fc178f4889d2f0aaf2c29`다. Git 아카이브 ID를 확인했으며 아카이브 SHA-256은 `317ef69b1c1475c413040549910e2915b0efba90c4df3b4b90c094a2aa8ef7e4`다. 이전 체크포인트에서 사용한 앱·래퍼 잠금 파일, 엔진 준비 입력과 253개 패치는 이 기준에서도 동일하다. [고정 엔진과 아카이브 절차](nr-26-ae5f0b50-checkpoint.md)

## 깊이 2 중첩 셀

체크포인트의 합성 HWPX 및 그 HWP 변환본을 사용했다. 두 단계 소유 경로로 `중첩 셀🙂`을 찾아 첫 한글 글자 뒤의 캐럿을 저장했다. 문서와 보기 저장소를 다시 열고 같은 경로, UTF-8 바이트 위치와 1쪽의 유한한 캐럿 좌표를 확인했다. 역방향 F5 블록은 앵커 (1, 1)에서 포커스 (0, 0)로 저장했다. 다시 연 문서에서 양 끝점의 방향과 네 셀의 영역을 확인했다. 잘못된 UTF-8 경계와 변경된 문서 지문은 거절됐으며, 두 문서와 합성 HWPX 원본은 보존됐다. 정확한 체크포인트의 기존 `real_nested_cell_paths_restore_in_hwp_and_hwpx`도 통과했다.

두 형식에서 문단 끝 이모지 다음 UTF-8 경계의 주소는 캡처·복원됐으나, 렌더러가 해당 위치의 캐럿 좌표를 반환하지 않았다. 첫 검사 명령이 문단 끝 캐럿의 좌표를 요구했을 때 실패한 로그는 `build/task17/81d2abc5/verification/nested-run.log`에 남겼다. 최종 검사는 본문 중간과 문단 끝의 캐럿 좌표 관찰을 각각 기록한다.

## 메모리 GDI 배치

합성 PDF의 승인 범위는 문서 2~6쪽이다. 기존 출력 순서 단위 테스트와 WinRT→메모리 GDI 테스트는 각각 1건 통과했다. 추가 검사는 아래 배열의 각 슬롯 중앙에서 예상 BGR 색을 확인했다. 빈 슬롯 중앙, 세로 거터와 인쇄 영역 바깥 표본은 흰색이었다.

| 선택 | 문서 쪽 순서 | 모아찍기 | 인쇄면 | 흰 빈 슬롯 |
| --- | --- | ---: | ---: | ---: |
| 홀수 역순 | 5, 3 | 2 | 1 | 0 |
| 홀수 역순 | 5, 3 | 4 | 1 | 2 |
| 짝수 역순 | 6, 4, 2 | 2 | 2 | 1 |
| 짝수 역순 | 6, 4, 2 | 4 | 1 | 1 |

최종 `build/task17/81d2abc5/verified/nested-print-checkpoint.json`은 검사 대상으로 명시한 항목에서 `AUTOMATED_PASS)이며 SHA-256은 `c70f7cd7fc20af59093e5e76a67cce315f34f4d2770625676ae5fba0a8db17ae`다. 같은 폴더의 `nested-run.log`에는 두 형식의 캐럿·블록 결과와 문단 끝 관찰값이, `parity-memory.log`에는 네 조합의 쪽 순서·인쇄면·빈 슬롯이 있다. 체크포인트 테스트 바이너리, 합성 입력과 검증에 사용한 인쇄 소스의 지문을 전후 대조했다.

## 재현

위 아카이브 절차에서 기준 SHA와 경로를 바꾼다. `$rustToolchain`과 `$mingwBin`은 고정 Rust·LLVM MinGW 경로다.

```powershell
$root = 'build/task17/81d2abc5'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact"
& ./scripts/Verify-NativeNestedPrint.ps1 -SourceDirectory "$root/source" `
  -CheckpointBuild "$root/exact" -CargoTargetDirectory build/task17/target `
  -RustToolchainDirectory $rustToolchain -MingwBinDirectory $mingwBin `
  -OutputDirectory "$root/verified"
```

실행기는 정확한 체크포인트의 기존 단위 테스트를 이름으로 선택한다. 추가 메모리 검사에서는 스냅샷 디렉터리에 복사한 앱의 기존 인쇄 테스트 모듈에 테스트 코드 한 파일을 포함해 컴파일한다. 추가 검사는 기존 색상 PDF, 메모리 DC와 DIB를 이용해 홀수·짝수 역순의 기대 순서와 색상, 종이 매수와 흰 슬롯 수를 대조한다. 합성 보기 상태와 임시 파일은 지정된 출력 폴더에 쓴다.

## 실환경 상태

앱 창에서의 실제 F5 입력과 탭 전환, 화면 읽기·IME, 한글 2024, 물리 프린터·스풀러, Agent 실계정과 최종 출시 판정은 `NOT_RUN`이다.
