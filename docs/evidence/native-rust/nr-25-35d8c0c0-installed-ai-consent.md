# NR-25/26 35d8c0c0 정규 설치 AI 동의 취소

제품 `35d8c0c0268be05586946bdc22305e680172037d`, 엔진 `2d33cc40da36477e`/256패치. 작업 01의 `build/rhwp-wrap/package-35d8c0c0/offline-kit`에서 설치했다. 게시 위치는 작업 17의 `build/task17/35d8c0c0/install-17/Jueony-0.1.0-win-x64`다. 키트 영수증과 게시본 검증을 통과했고 다음 지문은 입력·게시본에서 일치했다.

| 파일 | SHA-256 |
| --- | --- |
| `package.json` | `890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb` |
| `engine-source.json` | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |
| `jueony-editor-native.exe` | `16d092e1a929806e576803da7ae13fe649e4fe30a261c0887847859fdc7205f6` |
| `jueony-doc.exe` | `ca5483df2f29581ad4342b90fa6db97d10453841eb81e769cad19e6f889c896c` |
| `jueony-workspace.exe` | `c3a78d25c2af1aab05351abcf5dc1033424204785f849ae0cd083daba6847cb9` |

세 메뉴를 각각 HWP·HWPX의 독립 폐기 프로필로 실행했다. 실제 메뉴 이름·ID와 창 소유자를 대조했고, OpenAI `gpt-4.1-mini`가 지정된 합성 채팅에서 임시 합성 값으로 외부 전송 동의 창을 열었다. 목적지와 공개 고지에 로컬 경로가 없는 것을 확인하고 취소했다. 6건 모두 검사·정규 편집기 종료 코드 0, 응답·키 저장 창 및 자격증명 디렉터리 미생성, 원본·작업 사본·합성 업무 상태의 지문 보존을 확인했다.

| 메뉴 | 동의 전 조작 | HWP·HWPX 최종 로그 (각각 동일 SHA-256) |
| --- | --- | --- |
| A025 `1658` | 고정 트리의 `story.hwp/.hwpx` 재사용. 한 줄 입력 창에 합성 치환 문구를 입력했다. | `a025-{hwp,hwpx}-pass.log` · `ef85ca5e84f7f9e752b0be8169c00bcad25537340731bf2b6fe0ec5c00b5293e` |
| A042 `1659` | 작업 03의 두 구역 시료 조립을 재사용했다. `section-default-tabs.hwpx`에 지정 탭을 삽입하고 설치 CLI로 HWP를 생성했다. 설정 창의 4000을 확인하고 6500을 입력했다. | `a042-{hwp,hwpx}.log` · `33ed0337b0ac478de348a84a3f47eb1c656a21b2d3a6be7cc7b50669984c4fcc` |
| G125 `1660` | 실제 ‘다음 쪽’ 메뉴로 이동하고, 고지에서 둘째 쪽의 `page_index: 1`과 `table_cell_text_overflow`를 확인했다. | `g125-{hwp,hwpx}.log` · `b34e062d86c2a58bb28b0d661c958979a2710ed4b09f41fee24f0b3f9d439959` |

작업 13과 06의 하니스가 보존한 별도 시료 파일을 확인하지 못했다. A025는 고정 소스의 이야기 시료를 택했고, G125는 작업 06의 `layout_audit_fixture.rs`와 같은 쪽별 조건을 기존 엔진 API A005 HWPX에서 재구성했다. 한글 `한`이 담긴 1×2 가로 병합 표를 각 쪽에 두고 둘째 쪽의 표·셀 폭만 1,200 HWPUNIT으로 맞췄다. 설치 CLI로 HWP를 생성했다. 설치 CLI `audit`는 두 형식 모두 첫째 쪽 0건·둘째 쪽 `text_outside_cell` 1건을 확인했다. 문단 주소는 재구성 시료에서 1이다. `g125-audit.log`의 SHA-256은 `ecae15c2a46ac6bbb148c2a04880d863011c2e36e563b08576785c9206651141`이다.

재현은 새 폐기 프로필마다 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -ConsentMenu <1658|1659|1660> -ConsentDocument <시료> -SourceRoot <35d8c0c0 고정 소스> -InstallDirectory <게시 위치> -EditorSha256 <위 GUI 지문> -ScratchDirectory <새 스크래치>`로 실행한다. HWP에는 `-Hwp`를 추가한다. 로그와 재구성 시료 `a042-source.{hwp,hwpx}`, `g125-two-page.{hwp,hwpx}`는 `build/task17/35d8c0c0/`에 있다. 초기 A025 검수는 두 대상 선택 창을 항상 기다렸고 이후 선택적 초기값 속성을 엄격 모드에서 직접 읽어 실패했다. 최종 검사에서는 단일 대상의 직접 입력과 속성 존재를 처리했다.

실제 외부 공급자 연결·요청 전송·저장 키·응답 적용 및 OCR은 미실행이다. 새 빌드, 이전 f2 실행, 사용자 프로필과 계정, 공용 main·진행 문서·원격 변경은 없었다.
