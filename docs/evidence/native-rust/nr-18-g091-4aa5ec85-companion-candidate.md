# G091 잠금 아래 동반 발행 후보

기준 `4aa5ec852bf71b413365c82cd7752783603e024d`. 동일 저장소의 테스트 전용 발행기는 동반 바이트를 임시 파일에 써서 flush하고, 쪽·주소·리비전·형식·업무·본문 해시를 대조한다. 저장소 쓰기 잠금과 호출자의 업무 활성화 가드를 순서대로 잡은 후 현재 v3 전체 레코드 해시를 캡처 당시 기대값과 비교한다. 호출자는 가드가 유지되는 동안 업무 전환을 막아야 하며 저장소 잠금보다 먼저 이 가드를 획득한 채 저장소 쓰기를 기다리면 안 된다.

동일 증거 재시도는 기존 파일을 유지한다. 새 증거는 기존 선택을 제거한 다음 임시 파일의 원자 이동으로 확정한다. 헤드 검증이나 임시 파일 검증이 실패하면 기존 저장 상태를 건드리지 않는다. 제거 후 이동이 실패하면 v3만 남는다. 제품 자동 복구 writer에는 연결하지 않았다.

양형식 표적 `recovery_store::tests::companion_candidate_checks_exact_head_and_activation_under_lock`은 정상 발행, 동일 재시도, 잘린 임시 레코드·다른 쪽·다른 업무 세대 거절, 가드를 유지한 상태의 모의 이동 실패와 전진한 v3 헤드 거절을 다룬다. 이동 실패 뒤 동반 파일이 없고 기존 v3가 바이트 단위로 동일함을 비교한다. 전진한 헤드는 동반 파일 없이 기존 v3 판독기로 열었다. 기존 준비 엔진 캐시의 `47baa048` 하니스로 판독·고아 회귀를 재실행해 0.57초에 통과했다.

```powershell
& $cachedStore --exact recovery_store::tests::optional_v4_companion_never_replaces_v3_document_in_both_formats --test-threads=1
& $contractExe --exact recovery_store::tests::companion_candidate_checks_exact_head_and_activation_under_lock --test-threads=1
```

`17cdc602fe7d6aebea2f28c9639bf62c1d30b78f`의 새 표적은 가용 메모리 6,709,583,872바이트를 확인한 뒤 0.10초에 1건 통과했다. 엔진 `14adbbf83c779371`의 255개 패치와 기존 GNU Rust 1.93.1 캐시를 검증했다. Cargo 의존성 재빌드 없이 `rustc --test` 한 번에 `-C codegen-units=1` 및 링커 `--threads=1`을 사용했다. 실행 하니스 SHA-256은 `3bd98073467a9d91b969016dcf6447db01c6fb2cc770f03cfdbcdf4d6a14ea36`이다. 물리적인 임시 쓰기 장애와 실제 Win32 업무 전환·강제 종료는 이 후보 검사의 범위 밖이다.
