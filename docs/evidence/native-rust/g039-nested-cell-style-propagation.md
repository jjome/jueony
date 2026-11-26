# G039 깊이 1 중첩 셀의 문단 스타일 정의 전파

기준은 로컬 main `01b1fe6e3`다. 기존 중첩 셀 합성 시료에서 첫 번째 중첩 표의 일반 셀 하나가 실제 문단 스타일 ID를 참조하도록 구성했다. 이웃 셀과 보호된 외부 셀 안의 중첩 셀은 동일한 글자·문단 모양 자원을 공유하는 별도 스타일 ID를 쓴다.

`HwpDocument::update_style_shapes`로 문단 스타일 정의의 글자 크기와 정렬을 변경한다. HWP와 HWPX에서 각각 원래 ID, 새 상속 모양, 마지막 글자의 직접 서식, 이웃과 보호 셀의 원문·서식 및 엔진 스냅샷 원복을 검사한다. 이 시험은 G036의 선택 범위에 대한 직접 글자 모양 복사와 구별한다.

동일 형식의 사본을 재열어 기존 중첩 셀 부분 교체 API를 검증한다. 보호된 부모와 잘못된 논리 주소에 대한 거절 및 바이트 보존, 합법적인 보조 평면 문자 교체와 기존 직접 서식 보존, 래퍼 체크포인트 복원을 함께 확인한다. 제품과 엔진 코어는 수정하지 않았다.

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --lib g039 -- --test-threads=1 --nocapture
```

격리 Windows 재현 스크립트는 `build/rhwp-wrap/nr11-g039-nested/run.ps1`이다. 앞선 머리말 검증과 같은 준비 엔진 `2d33cc40da36477e`의 RLIB를 재사용했다. 단일 실행 파일에서 중첩 셀·머리말·각주 표적이 모두 통과했다(3건, 2.50초). 최종 로그는 `wrapper-runtime.log`다. Win32 메뉴와 편집기 Undo 명령은 실행하지 않았다.
