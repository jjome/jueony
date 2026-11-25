# NR-21 A010 대기 중 본문 선택 변경

기준 `0c055a8a9c7d7474dbf3ba5e3e71c3b28f811ba1`. 기존 A010 정규 메뉴 1655의 합성 WinHTTP 하니스는 전송 취소, 편집 거절, 탭 변경 및 정상 적용을 다뤘다. 이번 표적은 같은 탭·문단·리비전에서 텍스트 선택만 바꾸는 두 경우를 실행한다.

- 응답이 도착한 후 앱이 완료를 처리하기 전에 선택을 바꾸면 비교 창과 적용 메시지가 생기지 않아야 한다.
- 비교 창에서 승인하고 적용 메시지가 대기하는 동안 선택을 바꾸면, 그 메시지를 처리해도 문서 리비전과 디스크 원본이 유지되고 승인 큐가 비어야 한다.

제품 기준 소스와 새 회귀만 포함한 첫 하니스에서 HWP 첫 사례가 실패했다. 리비전이 그대로인 상태에서 비교 창이 열렸다. 그 실행은 첫 단언에서 중단했다. 수정은 A010의 스타일 생성 검토에 기존 문서·탭·리비전과 함께 캐럿과 선택 시작점을 묶고, 기존 승인 컨트롤러가 호출하는 비교 준비와 적용 경계를 통해 모두 재확인한다. 공유 창, 메뉴 등록, 모델 요청 및 N045는 수정하지 않았다.

## 재현

준비 엔진 `2d33cc40da36477e` 256패치와 같은 엔진의 작업 04 캐시, 작업 17의 호환 Windows 바인딩을 재사용했다. 로컬 스크립트 및 로그는 `build/rhwp-wrap/n045-app/a010-selection`에 있다. 기준 `baseline.log`와 `baseline.stderr.log`, 수정 `final.log`와 `final.stderr.log`를 보존했다. `run.ps1`은 폐기 프로필과 비활성 Win32 데스크톱에서 실행한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a010_style_create_rejects_moved_selection -- --ignored --nocapture --test-threads=1
```

수정 후 Win32 표적 1건이 통과했다. HWP와 HWPX 각각 비교 창 전과 승인 후 적용 대기의 선택 변경을 거절해 총 네 사례를 확인했다. 실제 공급자·사용자 키·문서는 사용하지 않았다. 이 회귀는 새 선택 변경 경계만 실행했으며 기존 정상 적용·재열기 시나리오 및 전체 제품 검사는 별도다.
