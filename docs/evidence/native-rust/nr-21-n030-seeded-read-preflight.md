# NR-21 N030 · 최초 읽기 전용 주소 요청

기준 `3ab5d598113bd44918cd58594197f9110927915b`.

`ApprovedDocumentContext`는 주소만 나열하고, 원문 읽기에 누적 4,000 Unicode 스칼라와 서로 다른 본문 문단 40개의 제한을 적용한다. 출시 앱의 `Preview`에서 `DocumentReadLoop`를 생성하고 호출하는 진입은 현재 격리 시험에 있다. 기존 읽기 제안 메뉴는 사용자가 직접 선택한 본문을 단일 일반 텍스트 요청으로 보낸다. R10의 `generate_body_tools_with`는 편집 제안용 본문 도구를 선언하므로 N030의 주소 나열·스칼라 조회 도구 포트로 재사용하면 읽기 전용 계약과 맞지 않는다.

첫 후보는 선택한 구역의 본문 주소만 최초 요청에 넣는 Win32 승인 모달과 일회성 데이터 생성 단계다. 공개 메뉴를 연결하려면 활성 구역·탭·채팅을 소유하는 호출부, 별도 전송 승인, 읽기 전용 도구 스키마 및 결과 승인이 추가로 필요하다. rhwp 엔진과 기존 문맥·편집 도구 권한은 변경하지 않는다.

모달은 주소가 속할 구역과 예산을 표시한다. 수락 뒤 첫 주소 페이지를 만든다. 주소 데이터는 본문 위치와 4,000 스칼라·40 문단의 상한만 직렬화하며 다음 페이지, 원문, 파일 경로, 업무와 채팅 설정은 담지 않는다. 발급된 토큰은 편집기와 문서 버전 및 탭·업무 리비전·채팅 모델에 묶인다. 새 문서 바꾸기, 세대 변경, 다른 채팅, 취소로 토큰을 소비할 수 없다. 준비 단계는 네트워크 승인을 발급하지 않는다.

합성 두 구역의 같은 장문과 표가 있는 HWP/HWPX를 실제 엔진으로 열어 두 번째 구역만 승인하는 격리 HWND 표적을 둔다. 첫 페이지의 정확한 40개 본문 주소와 메모리 JSON, 다른 탭·채팅·리비전·동일 바이트 재열기 뒤 거절, 취소, 기존 조회의 4,000번째와 4,001번째 스칼라 경계를 대조한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- n030_read_seed_scope_review_produces_only_current_body_addresses --ignored --test-threads=1 --nocapture
```

릴리스 영수증 `38f3b91a765d4b737173472365bdfc110ea7bfc8`이 생긴 뒤 잠금 파일과 준비 엔진 매니페스트를 대조하고 Windows GNU 단일 작업으로 링크했다. 영수증 SHA-256 `9870368daa3ec302b8862006a5e715ec8eacca04b163931aeb127c3f2ebc4848`. 실제 격리 HWND 양형식 표적 1건이 통과했다. 첫 실행은 HWPX 작성 직렬화와 재열기 직렬화의 차이 때문에 보존 비교에서 실패했다. 재열기 직후와 승인 뒤의 동일 문서 상태를 비교하도록 하니스를 수정해 통과했다. 활성 탭·채팅·문서 버전이 다른 경우에도 메모리 요청을 만들지 않았다.

출시 메뉴 진입, 모델의 읽기 도구 반복 실행, 공급자 전송은 아직 연결하지 않았다. `build/nr21-n030-read-seed/seed-run-final.log` SHA-256 `ddd9281bc9ae4b37efaa28faae004eff05b78f498e889f1a1f88996a92cb0a97`.
