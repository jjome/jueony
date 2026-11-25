# NR-25/26 27e4b1bc 정규 설치 G127 희소 미리보기

작업 17 · 2026-11-25 · Windows x64

기존 제품 `27e4b1bc395f93d413b954927884db9b7e19ce8e`, 준비 엔진 `2d33cc40da36477e`(256패치)의 키트 매니페스트·엔진 매니페스트·세 실행 파일과 설치 실행 파일을 재대조했다. 설치 GUI SHA-256은 `4c0514656cd0c8553c247e59e518e722df84d56cf21a722caf47ef0da52ab670`, 패키지 매니페스트는 `317b6830fdb4bd1b0135902db1bb7784f96776862a27d97999198e693e87b277`이다. [전체 설치 지문과 경로](nr-25-27e4b1bc-installed-b178-rectangle-axis.md)

기존 G127 합성 A4 세로 5쪽 파일을 작업트리로 복사했다. HWP SHA-256은 `4f7987012f2e18dd6664855ba52ed256d62281a7b95c5ad27a7e6777094d8b06`, HWPX는 `929e3e512ace1ea07f8be08b8eec29f0a6862537e30b66e554f2397d009b537d`였다. 원본과 검수용 입력·앱에 연 복사본의 해시를 보존했다.

별도 폐기 프로필 네 개에서 실제 파일 메뉴 `1041`의 범위 취소, `1,3,5` 입력, 실제 쪽 순서 창의 정순·역순, 미리보기 라벨, PDF 사본 선택 취소와 정상 저장을 확인했다. 네 편집기가 종료 코드 0으로 끝났고 종료 확인 시 남은 창은 없었다.

| 순서 | 모아찍기 | A4 출력과 빈 자리 | HWP·HWPX에서 동일한 PDF SHA-256 |
| --- | --- | --- | --- |
| 1·3·5 | 2쪽 | 2면, 둘째 면의 마지막 자리 비어 있음 | `0b7a3f072554ffe5d3fc43abe92c8a269b7c9e62768451e6b2111c66060ceaf5` |
| 1·3·5 | 4쪽 | 1면, 네 번째 자리 비어 있음 | `0fb937a7f837f582792993b9a716ddd1f3e81f1b42d59e760fcdf5d154669d32` |
| 5·3·1 | 2쪽 | 2면, 둘째 면의 마지막 자리 비어 있음 | `a45216d5d6d5941493321cce6de3ab591a0ceef7b151a0f385cccbb6746fbee5` |
| 5·3·1 | 4쪽 | 1면, 네 번째 자리 비어 있음 | `6964954f5809cce38c510b226d672011fa06f155dbac13cfc359bd044e399d18` |

PDF 구조에서 모든 면의 A4 치수(약 595.28×841.89 pt), 면 수, 배치 이미지 호출 `0,1,0`과 `0,1,2`를 대조했다. 정순 2쪽 PDF는 이전 픽셀 검증의 기록과 바이트가 같았다. 새 PDF 8개의 압축 해제 RGB 스트림을 비교해 세 이미지가 서로 다르며 정순·역순 각 예상 순서로 들어 있는 것을 확인했다. [기존 픽셀 기준과 정순 PDF](nr-19-14879ccd-g127-menu.md)

```powershell
$run = 'build/task17/27e4b1bc'
$i = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledPreviews.ps1 -Probe Pdf -Hwp:$hwp `
  -SparsePdfFixture $fivePageFixture -ReverseSparsePdf:$reverse `
  -SourceRoot "$run/source" -InstallDirectory $i.install `
  -EditorSha256 $i.sha256.'jueony-editor-native.exe' -ScratchDirectory $scratch
```

8개 PDF의 이미지 대조에는 `Compare-NativeSparsePreviewImages.ps1 -ForwardPdf <정순 4개> -ReversePdf <역순 4개> -VerifiedForwardSha256 <정순 2쪽 PDF 지문>`을 사용한다. 로그는 `build/task17/27e4b1bc/`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `sparse-hwp-forward.log` | `3549e459e36772404e6f56991afdc48580cc09a0f56e8028414c8d9b039648de` |
| `sparse-hwp-reverse.log` | `d0392120dcae83eadbf678f62d8218b98189c0b632f51768a9c1d509f24fac06` |
| `sparse-hwpx-forward.log` | `8879c0b6e390e8e7f4d63cf73a4f4d5faa6a0e79191eccf89f619b8d6b384bf9` |
| `sparse-hwpx-reverse.log` | `367effacfa5b02fd2f4de6d0eba8aafe638a5cff557233f38050cf821b9487ce` |
| `sparse-images.log` | `4e83c9cc96bb9d5c8cd76f57dcf4a6bd03f2bc6a37b2768466000c067f4d95b5` |

물리 프린터, 운영 서비스, 사용자 프로필, 새 빌드는 사용하지 않았다.
