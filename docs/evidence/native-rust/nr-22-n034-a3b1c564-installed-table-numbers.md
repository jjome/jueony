# NR-22 N034 설치본 표 숫자 인용

공식 오프라인 키트 제품 `a3b1c564223b8fbabe86bf54347937bd2af6b811`을 전용 작업트리의 빈 설치 루트에 복사 설치했다. 설치기 검증 매니페스트 SHA-256은 `f8b454546adcd00256e515e16365ae8889c3521b2c8b088e4c828f9041a26218`, 설치 GUI SHA-256은 `a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e`이다. 이 검수 전용 합성 자료와 빈 폐기 Known Folder를 사용했다. [이전 양형식 엔진·색인 근거](nr-22-n034-similar-table-numbers.md)

저장소의 합성 `apps/editor-native/tests/fixtures/narrow-table.hwpx`를 복사하고 `Contents/section0.xml`에 있는 2×2 표의 셀 텍스트를 행 우선으로 `정확 😀 47,500원`, `유사 147,500원`, `유사 47,500.50원`, `-47,500원 −47,500원`으로 바꿨다. 설치 CLI `jueony-doc.exe convert n034-table.hwpx n034-table.hwp`로 HWP를 생성했다.

실제 편집기 메뉴 **참고 자료와 AI 요청**에서 형식별로 하나의 연결 사본을 선택했다. `47,500` 검색의 결과가 정확히 한 건인지, 그 행의 발췌가 `47,500`인지, 읽기 전용 원본에서 `정확 😀 47,500원`과 **1구역 2번째 문단의 표 1 · 행 1 · 열 1 · 셀 문단 1**을 표시하는지 확인했다. HWP와 HWPX가 모두 통과했다. 각 창을 승인 전에 닫았고 편집기는 종료 코드 0이었다. 시료, 편집기 사본, 연결 사본, 폐기 업무 파일의 전후 SHA-256이 일치했다.

검수는 기준의 `scripts/Verify-NativeInstalledLocalMenuEntry.ps1`을 작업트리의 `build/n034-installed-a3b1/probe.ps1`로 복사해 선택 직후 발췌와 원본 열기 직후 좌표·문단을 대조하도록 보강했다. 제품 커밋의 `scripts/test-native-editor-portable-install.ps1`을 helper로 사용했다. 파일 경로·설치 해시·빈 폐기 Known Folder를 준비한 후 다음과 같이 실행한다.

```powershell
& "$out/probe.ps1" -PortableTestHelper "$out/helper.ps1" -InstalledEditor $editor -EditorSha256 a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e -Documents @("$out/n034-table.hwp","$out/n034-table.hwpx") -ScratchDirectory "$out/probe" -SearchText '47,500' -SkipSelectionRead
```

| 검수 파일 | SHA-256 |
| --- | --- |
| `n034-table.hwp` | `dbad062efe893bec8ce1d0c3f2daaed64d09830f771f8d33b01853cf6ae3ede2` |
| `n034-table.hwpx` | `a512aa6c2dac8fa8136538467d7545de6314730792d68a0e47369daed50b4e4d` |
| `probe.ps1` | `fd84275ba3adab54064710a718e821ba1d6ae0450224032ee0c97316bacb9c16` |
| `installed.log` | `6cedbf5ff3e1533e83a4cdd31675c11d160bfb2c5bac3c04d1b73b163ca33201` |

음수를 명시해 별도로 검색하는 설치 UI, 공급자 요청, 패킷 계측과 새 빌드는 수행하지 않았다.
