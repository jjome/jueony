# NR-15 N006 중첩 표 아래 캡션 꼬리 편집

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`, 준비 엔진 `2d33cc40da36477e`(256패치). 깊이 1 표의 기존 합성 시료에서 가운데 정렬된 아래쪽 한 줄 `Nested proof`를 사용했다. 비교 대상은 ASCII 글자 하나를 끝에 붙인 `Nested proofx`와 끝에서 하나를 뺀 `Nested proo`다.

기존 상단 단일 런 길이 변경의 레이아웃 가드를 아래쪽에 그대로 적용하는 실험에서 HWP 삽입이 `UnsupportedContent`로 거절됐다. 이 임시 변경은 제출 범위에서 제거했다.

두 형식의 아래 캡션 시작 높이는 192.58666666666667 DIP였고, 바로 위의 같은 표 셀 두 개의 끝은 부동소수점 합산에서 이 높이를 약 3×10⁻¹⁴ DIP 넘었다. 양의 면적을 그대로 검사하는 기존 가드는 이 접점을 겹침으로 분류한다. 실제 사본에 모델 편집을 적용한 독립 검수에서 양형식 모두 같은 표 소유 주소, 셀 투영 전체, 캡션의 수평 중심·세로 원점·높이가 유지됐다. 재열기 뒤 폭은 84.8267 DIP에서 추가 시 92.0533 DIP, 삭제 시 80.0800 DIP였다. 기존 동일 길이 명령은 두 교체를 거절했고, 거절 직후와 모델 실험의 체크포인트 복원 뒤 동일 형식의 기준 인코딩 바이트가 일치했다.

통합 기준 `734cf75450f8dd16ab749e14b96110d3935b5701`에서 0 간격 시료의 셀 글자 `나머지`가 캡션 쪽으로 약 1.88 DIP 돌출하는 실제 교차도 확인했다. 이 시료는 계속 무변경 거절한다. 성공 표적은 간격을 HWP 단위 180으로 설정해 실제 교차가 없는 합성 시료를 사용한다. 스키마 26 증거의 3개 런 및 스키마 27 증거의 단일 런을 생성하는 상단 호출은 아래쪽 검사 없이 유지한다.

별도 수동 연결 후보는 본문 한 쪽에서 읽기가 이미 검증된 가운데 정렬 단일 런 아래 캡션의 끝 영문자 하나만 허용한다. 같은 소유자의 바로 위 셀과의 수직 접점에서 좌표 크기에 비례한 반올림 오차(`4 * f64::EPSILON * max(abs(y), 1)`)만 허용한다. 다른 표 소유자나 실제 수직 교차는 거절하고, 보이는 도형·양식 개체 등의 렌더 경계와 교차하는 경우에도 거절한다. 이 변경은 기존 동일 길이 명령과 상단 경로에 적용하지 않는다.

Windows 제품 명령의 `confirm_local_nested_caption`은 모달을 열기 전에 TSF 조합을 확인하고, 승인 뒤 TSF·업무·탭·원본을 재확인한다. 이 검사는 소스로 확인했다. 실제 TSF/Win32 모달과 GUI Undo는 실행하지 않았다.

## 재현

`cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 nested_caption_public_edit_probe -- --test-threads=1 --nocapture`

통합 배치의 합성 Win32 대상은 `window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval`이다. `--features native-isolated-desktop-tests`가 필요하다. 기존 네 방향 동일 길이 및 상단 꼬리 사례에 아래 꼬리 추가·삭제, 양형식, 취소·보호·원본/업무 변경 거절, Undo/Redo와 동일 형식 재열기를 추가했다. 래퍼 대상은 같은 표 접점 허용, 이웃 표 및 같은 표의 실제 교차 거절, 보이는 개체 교차 거절을 검사한다.

고정 엔진 Windows RLIB를 재사용했다. 준비 엔진의 base pin은 `1a76570e833917d15817415a53c09ad61ab3203f`, RLIB SHA-256은 `4E551C6AE8BA8805064A74EAB8F8F3729EB3E00D999D15B7E5D794857B2CF406`이다. 이전 모델 실험은 `build/rhwp-wrap/nr15-n006-bottom/raw-probe.log`에 있다. 최신 통합 브랜치에서는 `build/rhwp-wrap/n006-integration-734cf7545/wrapper-runtime.log`의 래퍼 표적 1건과 `final/windows-type.log`의 Win32 테스트 메타데이터 컴파일이 통과했다. Win32 실행과 상단 매크로 회귀의 독립 실행은 통합 배치에 남겼다. 상단 매크로 필터는 `korean_caption_recording_hwp_hwpx`다.
