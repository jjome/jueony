# NR-23 N040 · 정규 설치본 업무 양식 사본

제품 기준 `35d8c0c0268be05586946bdc22305e680172037d`. 이전 N038 검증에서 설치한 동일 오프라인 키트를 재사용했다. 설치 매니페스트 SHA-256 `890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb`, GUI `16d092e1a929806e576803da7ae13fe649e4fe30a261c0887847859fdc7205f6`, CLI `ca5483df2f29581ad4342b90fa6db97d10453841eb81e769cad19e6f889c896c`을 대조했다.

새 폐기용 Known Folder에 SYN-N040-001 v1의 기존 합성 정의만 넣었다. [합성 시료 규격](nr-23-n040-local-fixture-audit.md)의 한 문단 텍스트를 설치 CLI로 HWPX와 HWP에 넣었다. 정규 Win32 MacroLibrary에서 `term=검토 완료`를 입력하고 원문과 결과가 실제 검토 창에 보이는지 확인했다. 양형식에서 검토 취소와 승인 후 파일 선택 취소 모두 새 파일 및 탭을 만들지 않았다. 기존 대상 선택은 거절됐고, 새 경로에서는 승인된 사본을 별도 탭에서 열었다. 설치본을 별도 프로세스로 실행해 두 사본을 각각 열고 설치 CLI로 형식과 최종 본문을 확인했다.

| 형식 | 원본 및 기존 대상 SHA-256 | 승인 사본 SHA-256 |
| --- | --- | --- |
| HWP | `d0cf25737c7763d384a06bf96b2100b0eefe79af8ebf6141fae26076e36d5555` | `aa14b1005b29effae51fb0a56d424f9c77dd29bdbf98ba8de2aa9dbaefbe4200` |
| HWPX | `8a1fb5d5d2af82a70fdbaddaf9c58eccb1cade8729559e20169d1fdd26d8175f` | `26f4a97e8c20eef0817abe51fad37a1545c72bb1b9d14be376cfd3e930cc8c1b` |

초기 하니스가 혼합 경로 구분자를 Shell 입력에 전달해 IDOK에서 진행하지 못했다. 파일 선택 전에 Windows 절대 경로로 정규화한 뒤 양형식 최종 시험은 종료 0이었다. 실제 기관 양식·운영 프로필·새 빌드·패키지는 사용하지 않았다.

~~~powershell
$root = (Get-Location).Path
$install = "$root/build/rhwp-wrap/nr23-n038-installed-35d8c0c0/install/Jueony-0.1.0-win-x64"
$run = Join-Path ([IO.Path]::GetTempPath()) ('nr23-n040-' + [guid]::NewGuid())
& "$root/docs/evidence/native-rust/nr-23-n040-installed-form-copy.ps1" `
  -SourceRoot $root -InstallDirectory $install -ScratchDirectory $run
~~~

빈 폐기용 Known Folder에서만 실행한다. 설치 파일이 없는 경우에는 앞선 [정규 설치본 재생 근거](nr-23-n038-installed-rectangle-replay.md)에 있는 같은 키트로 포터블 설치한다.
