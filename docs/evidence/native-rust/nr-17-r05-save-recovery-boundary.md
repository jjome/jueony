# NR-17 R05 저장 및 복구 계약

로컬 main `a1be379ce`를 읽기 전용으로 대조했다. 실행 파일은 `469692cf0`의 공유 저장소에서 만든 기존 Windows GNU 소형 하니스다. 두 기준의 `storage.rs`는 동일하다. 제품 변경 없이 근거를 추가했다.

| 완료 조건 | 네이티브 검증 범위 |
| --- | --- |
| 검증 저장만 Written | FileSession은 저장 성공 뒤에만 Written을 반환한다. 양형식 게시 후 공유 잠금으로 readback을 막는 시험에서 기존 바인딩은 새 바이트를 채택하지 않았고 명시 재열기 뒤 후속 저장이 성공했다. [N043 실행과 앱 분기](nr-17-n043-post-publish-readback-469692cf.md) |
| 외부 변경 | 아래 새 Windows 실행에서 바이트가 같은 교체본도 파일 ID 기준으로 구분했다. 기존 파일 및 교체본을 보존했다. |
| 취소 및 사본 내보내기 | [N001 실제 Shell Save As](nr-17-n001-caption-shell-save-as.md)의 합성 취소·저장·사본 재열기는 네이티브 근거다. 웹 download 확인은 별도 제품 계약이다. |
| 기존 복구본 보존 | 양형식 복구 레코드 교체에서 쓰기 거절 시 기존 바이트와 ID가 유지되고 잠금 해제 후 재시도가 성공했다. [저장소 게시 진단 및 재시도](nr-17-recovery-publish-diagnostic.md). 강제 종료 후 복구에는 별도의 [Windows 격리 앱 실행](nr-26-8b7a97843-recovery-r05-g091.md)이 있다. |
| 암호 설정 후 평문 복구 차단 | 현재 네이티브 저장·복구 호출 경로에서 암호 설정 저장 후 기존 평문 체크포인트를 삭제하는 연결을 확인하지 못했다. 암호 설정은 네이티브 B128에서도 연결 대기다. |

리팩터 원본은 [웹 파일·복구 검증](../parallel-implementation-2026-11-22/file-open-close-recovery.json)에서 자동 복구가 꺼진 상태의 암호 Save As가 기존 평문 체크포인트를 지우는 것과 암호 파일을 다시 열 수 있음을 확인했다. 이 결과는 네이티브 완료 근거에 합산하지 않는다. **네이티브 R05는 완료를 추천하지 않는다.** 암호 설정 저장 연결과 기존 평문 체크포인트의 정리 및 후속 생성 차단을 합성 문서로 검증해야 한다.

## 새 소형 Windows 실행

폐기 TEMP/TMP에서 아래 기존 표적만 실행했다. HWP/HWPX 확장자를 번갈아 사용한 저장소 수준의 합성 바이트 시험이다. 바이트가 같은 교체 파일의 Windows 파일 ID가 다름을 확인하고, 기존 바인딩 읽기는 Changed, 쓰기는 실패하며 교체 지문과 옮긴 원본이 보존됨을 검사한다. 1건 통과, 0건 실패, 16건 필터링, 0.04초.

```powershell
$env:TEMP = (Resolve-Path build/n043-readback/tmp).Path
$env:TMP = $env:TEMP
& ./build/n043-readback/probe.exe storage::tests::a_replacement_with_identical_bytes_is_not_the_bound_file --exact --nocapture --test-threads=1
```

원시 로그는 `build/n043-readback/r05-same-bytes.log`, SHA-256 `2daeb1715b561e5ee1d2a808353a351a0ed489d7f16b487b2ee9e620c2effc6d`다. 이번 실행은 형식 디코딩, GUI, 설치판 또는 암호 설정을 포함하지 않는다.

## 1851 후속

동일 형식의 별도 암호 사본을 HWP와 HWPX 각각의 Win32 메뉴에서 저장·재열었다. 열려 있는 일반 원본에는 새 암호를 설정하지 않으므로 기존 원본의 바인딩, Undo와 복구본을 유지한다. 보호 문서를 암호로 열어 편집할 때의 복구 수명과 기존 바인딩을 보호로 바꾸는 흐름은 후속 범위다. [격리 Win32](nr-26-b4ed1a334-batch6-integration.md) · [보호 문서 일반 열기 거절과 복구본 유지](nr-17-r05-protected-open-boundary.md)
