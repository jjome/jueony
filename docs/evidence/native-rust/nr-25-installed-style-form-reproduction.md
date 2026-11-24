# NR-25 설치본 문단 스타일·업무 양식 사본 재현

| 앱 기준 | 실제 검수 결과 |
| --- | --- |
| `2451266b076d00b35c38fee4010752f75b28d423` | 오프라인 설치본에서 문단 스타일 창과 HWP·HWPX 업무 양식 저장을 확인했다. |
| `93e5e0a6` | 제품 하니스의 스타일 테스트 1건이 통과했다. 일반 릴리스 컴파일에서 `E0599`가 발생해 이 기준의 설치 키트는 생성하지 못했다. |
| `8a566a23` | 자료를 고정할 때 확인한 로컬 main이다. 릴리스 오류가 난 호출이 같은 형태로 남아 있음을 소스에서 확인했다. 이 커밋의 빌드와 GUI는 실행하지 않았다. |
| `59c36598` | 릴리스 수정 반영 후 오프라인으로 빌드했다. 별도 설치본에서 스타일 양형식 재열기, 양식 사본, 업무별 시작 복구를 확인했다. [검수 기록](nr-25-main-59c36598.md) |

직전 설치 키트의 매니페스트 SHA-256은 `845a1fec05b2a73a4b9b083b9851ac318fe6f8b49d4350169e85b0c10e118116`이다. [빌드 영수증](nr-25-2451266b/verification-editor-build.json) · [지정 기준의 릴리스 및 하니스 증거](nr-25-main-93e5e0a6-style.md)

## 문단 스타일

설치된 편집기에서 새 문서에 `ABC`를 입력한다. **편집 → 본문 찾기**에서 `B`를 찾고 창을 닫는다. 상태줄에서 검색 결과 1건을 확인한 뒤 **편집 → 새 문단 스타일**을 실행한다. 확인 지점은 스타일 이름 입력 창이다. 검수는 창을 취소한 뒤 설치 파일의 해시를 재확인한다. [실제 메뉴 로그](nr-25-93e5e0a6-style/native-menu.txt) · [선택 화면](nr-25-93e5e0a6-style/new-style-selected.png) · [팝업 화면](nr-25-93e5e0a6-style/new-style-dialog.png)

## 업무 양식 사본

검수기가 동봉한 합성 DOCX를 설치본의 문서 CLI로 가져와 HWPX 원본을 만들고 HWP도 준비한다. 빈 폐기 프로필에 합성 업무와 반복 치환 정의를 작성한다. 각 형식에서 **업무 반복 치환 정의**로 합성 양식을 선택하고 **본문 반복 치환 → 업무 양식 사본 확인 → 새 파일로 저장**을 거친다. 검수기는 새 사본을 재열어 두 곳의 `CITE-48000`이 모두 `합성 승인`으로 바뀌었는지 확인한다. 문서 원본, 합성 DOCX, 설치 파일의 해시도 비교한다. [설치 로그](nr-25-2451266b/forms-consumer.txt) · [합성 DOCX](../../../scripts/native-verification/fixtures/business-form.docx)

## 자동 재현

PowerShell 7에서 저장소 루트를 기준으로 실행한다. 각 명령에 별도의 빈 폐기 Known Folder가 필요하다. `-BuildRun` 경로에는 같은 빌드의 `kit/package`와 `New-NativeEditorOfflineKit.ps1` 결과를 저장한 `kit-result.json`이 있어야 한다. 두 검사는 설치된 편집기를 사용하며 양식 검사는 문서 CLI가 포함된 키트를 요구한다.

```powershell
pwsh -File scripts/native-verification/Test-InstalledKeyboardNotes.ps1 -BuildRun build/nr25/main-2451266b -ScratchDirectory build/nr25/main-2451266b/consumer-style-new -Mode NewStyle
pwsh -File scripts/native-verification/Test-InstalledKeyboardNotes.ps1 -BuildRun build/nr25/main-2451266b -ScratchDirectory build/nr25/main-2451266b/consumer-forms-new -Mode Forms
```

제품 수정 후보에 대해 `cargo build --locked --offline --release --target x86_64-pc-windows-gnu`가 통과하면 후보 커밋·Cargo.lock·준비 엔진을 기록한 영수증으로 별도 키트를 만든다. 위 두 명령의 빌드 경로와 임시 폴더를 후보 전용 경로로 바꿔 실행하면 구형 설치본의 결과와 구분할 수 있다.
