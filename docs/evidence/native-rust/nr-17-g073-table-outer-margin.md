# NR-17 G073 표 바깥 여백 저장

기준은 `ec676e5e05ef6142ba509ea21029af1a4a8b1383`이다. 준비 엔진 `51a97fdb577378f1`의 base와 패치 254개 해시를 확인했다. 기존 `table-outer-margin-owner.patch`의 SHA-256은 `6132e26aa3a5b14f506f425d79930882a5c48092eac8e96bc4c8735cc8d42db3`이다. 패치는 배치·HWPX용 표 모델과 HWP용 공통 개체 모델을 함께 갱신하며 raw CTRL 캐시가 있으면 함께 갱신한다. [기존 동작](../../94-table-width-and-outer-margins.md)

이전 합성 `style-management-2026-10-13/final-verified/table-caption.hwpx`를 바탕으로 바깥 여백을 `[617, 823, 1029, 1237]` HWPUNIT으로 설정했다. 안 여백과 9개 셀 여백 `[510, 510, 141, 141]`, 캡션의 RIGHT·너비 8504·간격 850, 본문과 표 내용은 유지했다. 첫 변환은 `ContentLoss`였다. 준비 엔진 진단은 문단 번호 정의의 확장 8–10단계를 유일한 손실로 보고했다. 양형식 시료를 만들기 위해 합성 파생본의 `Contents/header.xml`에서 해당 `paraHead` 세 개만 제거했다. 최종 시료 SHA-256은 `4cf35b948425b1fe704b8c8414fddc4ecc6261e905da9a0ce038bce4ac02a1ef`다.

제품 파일 포트로 각 형식의 작업 사본을 열어 일반 저장·별도 편집기 재열기를 두 차례 반복했다. 각 재열기에서 페이지·표·셀 위치 및 내용, 주변 본문을 대조했고, 재열린 모델의 HWPX 투영에서 바깥 여백·안 여백·셀 여백·캡션 속성을 각각 읽어 비교했다. 별도 원본 바이트도 일치했다. 양형식 구조 SHA-256은 `33322dab1f99558420d84b039cfdf5c5e5ed56d9ca33635106a323c67303290b`, 속성 SHA-256은 `b7a799802a5b5073d4ab85e162af1a302b2956ee6664baf11d36e6c4ecfd837a`였다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g071/target --test native_multipage_storage -- --nocapture
```

`TEMP`와 `TMP`는 worktree의 `build/g073/profiles`를 가리켰다. Windows GNU 제품 표적 8건이 통과했다. 실행 근거는 `build/g073/engine.log`, `probe.log`, `product-verified.log`에 있다. 제품·엔진 구현은 수정하지 않았다. 이 회귀는 저장 보존을 검증했다. 바깥 여백 설정 UI, 독립 한글 재저장, 별도 HWPX 셀 안 여백 편집은 실행하지 않았다.
