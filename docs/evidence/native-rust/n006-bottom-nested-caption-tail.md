# NR-15 N006 중첩 표 아래 캡션 꼬리 편집

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`, 준비 엔진 `2d33cc40da36477e`(256패치). 깊이 1 표의 기존 합성 시료에서 가운데 정렬된 아래쪽 한 줄 `Nested proof`를 사용했다. 비교 대상은 ASCII 글자 하나를 끝에 붙인 `Nested proofx`와 끝에서 하나를 뺀 `Nested proo`다.

기존 상단 단일 런 길이 변경의 레이아웃 가드를 아래쪽에 그대로 적용하는 실험에서 HWP 삽입이 `UnsupportedContent`로 거절됐다. 이 임시 변경은 제출 범위에서 제거했다.

두 형식의 아래 캡션 시작 높이는 192.58666666666667 DIP였고, 바로 위의 같은 표 셀 두 개의 끝은 부동소수점 합산에서 이 높이를 약 3×10⁻¹⁴ DIP 넘었다. 양의 면적을 그대로 검사하는 기존 가드는 이 접점을 겹침으로 분류한다. 실제 사본에 모델 편집을 적용한 독립 검수에서 양형식 모두 같은 표 소유 주소, 셀 투영 전체, 캡션의 수평 중심·세로 원점·높이가 유지됐다. 재열기 뒤 폭은 84.8267 DIP에서 추가 시 92.0533 DIP, 삭제 시 80.0800 DIP였다. 기존 동일 길이 명령은 두 교체를 거절했고, 거절 직후와 모델 실험의 체크포인트 복원 뒤 동일 형식의 기준 인코딩 바이트가 일치했다.

공개 명령 후보의 후속 실행은 가용 메모리 약 0.82 GiB에서 링크 전에 중단됐다. 후보 패치는 아래 무시 경로의 `manual-candidate.patch`에 보관했다. 같은 소유자의 바로 위 셀에만 수직 반올림 오차를 허용하고, 그 외 교차는 기존 검사를 유지한다. 이 패치의 컴파일·동작을 확인한 뒤에 제품 반영을 판단해야 한다.

Windows 제품 명령의 `confirm_local_nested_caption`은 모달을 열기 전에 TSF 조합을 확인하고, 승인 뒤 TSF·업무·탭·원본을 재확인한다. 이 검사는 소스로 확인했다. 실제 TSF/Win32 모달과 GUI Undo는 실행하지 않았다.

## 재현

`cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 nested_caption_public_edit_probe -- --test-threads=1 --nocapture`

실행은 기존 동일 엔진 Windows RLIB를 직접 재사용했다. 준비 엔진의 base pin은 `1a76570e833917d15817415a53c09ad61ab3203f`, RLIB SHA-256은 `4E551C6AE8BA8805064A74EAB8F8F3729EB3E00D999D15B7E5D794857B2CF406`이다. 전용 worktree의 무시 경로 `build/rhwp-wrap/nr15-n006-bottom`에 `run.ps1`, `raw-probe.log`(1 통과), `initial-guard.log`(의도한 거절 확인)와 링크 전 중단 로그 `runtime.log`가 있다.
