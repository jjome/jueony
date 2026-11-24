# G097 겹침 HWP의 독립 Windows 저장 보호 검사

기준은 `8b06b04652f4c22429a1571f452077825a5a148b`다. 기존 통제 G105 `overlap-body-native/multiline.hwp`의 SHA-256 `7efc35816157338223ac3a7e2a0df61a572e56a55affbf47f3010f845e6ab524`를 대조해 워크트리의 무시 경로로 복사했다. 이 HWP에는 한 쪽의 두 표와 후속 여러 줄 본문이 있다. 검사는 복사본만 편집했다.

Windows 실제 파일 ID는 볼륨 일련번호와 128비트 ID를 `FileIdInfo`로 읽었다. 원본과 기존 대상은 바이트를 직접 비교하고, 전용 작업 폴더의 모든 파일 이름을 실패 전후에 대조했다. 파일 목록으로 확인한 것은 실패가 반환된 뒤의 잔류 임시 파일이다. 편집기의 문서 저장 세션을 통해 일반 저장과 다른 이름 저장을 실행했으며, 셸 파일 선택기와 변환은 검사 범위에서 제외했다.

```powershell
$env:G097_SYNTHETIC_HWP = (Resolve-Path 'build/rhwp-wrap/g097/multiline.hwp').Path
$common = @('test','--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target-dir','build/rhwp-wrap/target-r14','--target','x86_64-pc-windows-gnu','--features','native-isolated-desktop-tests')
cargo @common --bin jueony-editor-native g097_hwp_overlap_save_failures -- --ignored --nocapture
cargo @common --lib native_storage::tests
```

사용한 입력 묶음의 원래 위치와 두 양성 시료 해시는 [G105 근거](nr-17-g105-prepared-overlap-tail.md)에 있다. 확인한 캐시에는 과거 혼합 재배치 반례의 바이너리가 없었으며 비교 결과는 남아 있다. 이번 검사는 SHA가 고정된 지원 겹침 HWP에서 OS와 대상 보호가 실패할 때의 계약을 확인한다.

| 실패 | 확인 기준 |
| --- | --- |
| 일반 저장, 읽기 허용·삭제 공유 거부 | 실제 Windows `PermissionDenied`. 원본 파일 ID와 바이트 유지, 반환 후 임시 파일 없음. |
| 일반 저장, 같은 바이트의 새 파일 ID가 경로를 차지 | `ExternalChange`. 원래 파일과 교체 파일의 ID와 바이트 유지, 반환 후 추가 파일 없음. |
| 다른 이름 저장, 원본과 같은 이름 또는 별도 기존 파일 | `TargetExists`. 두 파일의 ID와 바이트 유지, 반환 후 임시 파일 없음. |
| 다른 이름 저장, 없는 대상 폴더 | `NotFound`. 대상 및 추가 파일 없음, 원본 ID와 바이트 유지. |

실패 뒤 활성 탭, 문서 버전, dirty, 저장 연결, 캐럿·선택, 편집한 본문과 표·셀 배치가 유지됐다. Undo와 Redo는 한 번의 기존 편집에 동작했다. 게시가 끝난 뒤 최종 재읽기에 실패하는 경우는 `OutcomeUnknown`이며, 이미 교체된 파일을 되돌린다는 보장은 없다. 기존 저장소 검사 16건에서 부분 쓰기·오염된 임시 파일, 다른 파일 ID 및 게시 이후 재읽기 실패를 별도로 확인했다. 이 주입 검사는 제품 문서 세션에 직접 가한 실패가 아니다.

최종 격리 Windows 검사 1건이 통과했다. 다른 이름 저장 직후 사본을 독립 편집기로 다시 열어 편집한 후속 본문과 두 표·셀의 주소와 경계를 확인했다. 같은 편집기에서 Undo 뒤 정규 저장에 성공했고 사본의 파일 ID가 교체됐으며, 다시 연 배치는 입력과 일치했다. 원본, 교체 파일 및 기존 대상 바이트를 보존했다.

로그는 `build/rhwp-wrap/nr18-g097-bin-g097_hwp_overlap_save_failures.log`와 `build/rhwp-wrap/nr18-g097-lib-native_storage--tests.log`에 있다. 사용한 통제 입력에서 제품 결함은 재현되지 않았으므로 테스트와 근거만 추가했다. 과거 혼합 재배치 반례의 제품 차단, 실제 저장 선택기, 변환, 한글 출력 및 비로컬 파일 시스템은 미검증이다.
