# NR-23/25 N038 · 정규 설치본의 기존 사각형 기록 재생

제품 기준 `35d8c0c0268be05586946bdc22305e680172037d`. 기존 오프라인 키트 `package/package.json` SHA-256 `890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb`. 공식 엔진 `2d33cc40da36477e` 256패치. 기존 설치 스크립트로 격리 작업트리에 포터블 설치하고 설치 GUI `16d092e1a929806e576803da7ae13fe649e4fe30a261c0887847859fdc7205f6` 및 CLI `ca5483df2f29581ad4342b90fa6db97d10453841eb81e769cad19e6f889c896c` SHA-256을 대조했다.

합성 사각형은 기존 Win32 표적의 `basic-rectangle.hwpx`이며, 기존 256패치 Win32 표적의 캐시 라이브러리에 작은 생성기만 링크했다. 생성기는 격리 디렉터리에 HWP 너비 7200→7500, HWPX 높이 3600→3900의 스키마 13 기록을 만든다. 기록 SHA-256은 `70eea97fd1de0c4bd91743e620f0e29ce836da8f338050be824b8ab17c5911fd`다. 정규 GUI는 비어 있는 폐기 Known Folder에 이 기존 기록을 복사한 뒤에만 실행한다. 정규 GUI에서 새 기록은 게시하지 않았다.

두 형식에서 정규 MacroLibrary의 기존 기록 선택, 소유 검토 대화상자의 전후 값과 취소, 실제 승인·재생을 확인했다. 첫 Undo에서 원래 크기가 복원되고 두 번째 Undo 뒤에도 그대로였으며, 한 번의 Redo에서 승인한 축 크기가 복원됐다. 메뉴 활성 상태만으로 이력 개수를 판단하기 어려워 실제 치수를 대조했다. 같은 형식의 재생·Undo 사본 둘 다 설치 실행 파일의 새 프로세스로 재열고 P에서 치수를 확인했다. 저장 XML의 단일 사각형, 반대 축, 위치·선·채움 및 주변 텍스트가 유지됐다. 입력 문서와 기존 기록 바이트를 보존했다. 전체 빌드나 새 패키지는 만들지 않았다.

| 사본 | SHA-256 |
| --- | --- |
| replayed.hwp | `999f077589071d2c2a79be534a330eb0b1d6448be3c4ebb645d00bdb90402ebe` |
| undone.hwp | `6763e346628c2b5e80fa45ed4f84e5bd3a7b3b86e0b40df8b87498208cfa7949` |
| replayed.hwpx | `d4ca67b35abf572ca794e45980c7008b40b5cbe53f499bf768ef7f65f0f5d5ef` |
| undone.hwpx | `15e3c7d9b82079ad67d1d452473a7a4dd490f7a08aee1db53594222ec8de5d99` |

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-installed-35d8c0c0'
# 공식 256패치 Win32 표적의 의존성 인수와 라이브러리를 사용하는 생성기
& "$out/seed.ps1"
# 정규 설치본은 지정 키트의 Install-NativeEditorPortable.ps1을 사용
$root = (Get-Location).Path
$run = Join-Path ([IO.Path]::GetTempPath()) ('nr23-installed-' + [guid]::NewGuid())
& "$root/docs/evidence/native-rust/nr-23-n038-installed-rectangle-replay.ps1" `
  -SourceRoot $root -InstallDirectory "$root/$out/install/Jueony-0.1.0-win-x64" `
  -FixtureDirectory "$root/$out/fixtures" -ScratchDirectory $run
~~~

생성기 소스와 정규 GUI 시험 스크립트는 이 문서 옆에 있다. 절대 경로의 비어 있는 시료 출력 디렉터리와 비어 있는 폐기 프로필이 필요하다. 키트 검증·설치 및 생성기 산출물은 위 작업트리 무시 경로에 있다.
