# G091 명시 폐기 시 정확한 동반 파일 정리

기준 `d27acdc7bb54bde8ea407abbee0923262aa85ba6`. 기존 복구 저장소 잠금에서 선택된 ID의 `.snapshot` 삭제가 성공한 뒤에만 같은 디렉터리와 ID의 `.selection-v4`를 확인한다. 일반 파일만 삭제하며 디렉터리·심볼릭 링크·Windows 재분석 지점은 건너뛴다. 디렉터리 열거나 검사하는 재귀 순회는 없다. 동반 파일을 삭제할 수 없으면 기존 v3 폐기 성공을 그대로 반환한다. 기본 기록이 없거나 삭제에 실패하면 동반 파일을 건드리지 않는다.

격리 Win32의 실제 복구 메뉴에서 HWP는 동시 읽기 핸들이 동반 삭제를 차단하고, HWPX는 동반 파일 삭제가 성공하는 경우를 검증한다. 양쪽 모두 대상만 폐기됐다는 성공 문구와 남은 목록을 읽고, 나머지 초안·동반 파일·다른 업무 원본 레코드와 입력 파일을 바이트로 비교한다. 별도 재시작은 HWP에 남은 고아가 열거되지 않으며 두 형식 모두 다른 초안만 복구할 수 있는지 확인한다.

```powershell
& $testExe --exact window::recovery_process_test::recovery_menu_discards_only_v3_target_with_unusable_companion --nocapture --test-threads=1
```

255패치 엔진 `14adbbf83c779371`의 준비 매니페스트를 대조했다. Rust 1.93.1 GNU와 기존 엔진·의존성 캐시를 사용했고, 마지막 빌드 전 가용 메모리는 5,344,980,992바이트였다. Win32 하니스 SHA-256 `cb7a7538eb92bb99deeb2f4ee0ab1524df2ab6eeafbfad5ac353f67632fa34e4`에서 양형식 표적 1건이 2.16초에 통과했다. 실제 사용자 저장소는 사용하지 않았다.
