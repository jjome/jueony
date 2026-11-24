# NR-23 표 재생 문맥 검증

표 셀 문단을 기록할 때 셀 캐럿이 위치한 페이지에서 대상 표가 소유한 셀 영역을 읽는다. 페이지 번호, 셀 좌표, 영역 경계의 지문을 기록한다. 승인 적용과 양식 사본 재생에서 이 지문과 기존 텍스트 문맥을 비교한다. 같은 좌표와 텍스트를 가진 표라도 셀 폭이나 페이지 내 영역 구성이 다르면 거절한다. 완전히 동일한 텍스트와 기하를 가진 별도 양식은 이 증거만으로 구분할 수 없다.

새 표 기록은 스키마 4를 사용한다. 스키마 1·2의 명령은 기존과 같이 실행할 수 있다. 스키마 3 표 기록은 재열 수 있으며 스냅샷을 보존한다. 이전 표 기록에는 대조할 기하가 없으므로 재생이 거절되며 원래 양식에서 다시 검토하고 기록해야 한다. 스키마 3에 스키마 4 증거가 들어간 파일은 손상으로 처리한다.

## 검증

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr23/target --target x86_64-pc-windows-gnu --lib nr23_
```

HWP·HWPX에서 셀 좌표와 텍스트는 같고 표 너비만 다른 사본의 거절, 원본·기록 바이트 보존, 이전 스키마 로딩 및 기하가 일치하는 사본의 승인 저장·재열기를 확인한다. 기존 Window 연결 계약은 그대로 적용한다.

Windows GNU 캐시로 빌드한 `build/rhwp-wrap/nr23/geometry-tests.exe nr23_`는 5개 통과했다. `macro_`는 13개 통과했고 Windows junction 권한이 필요한 1개는 건너뛰었다. 로그는 `build/rhwp-wrap/nr23/geometry-tests.log`에 있다.
