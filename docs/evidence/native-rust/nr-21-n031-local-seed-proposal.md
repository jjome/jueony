# NR-21 N031 · 로컬 주소 시드의 한 문단 제안

기준 `03df556de80f03afa79c1ef182bbb3f8f9873da9`의 별도 후속이다. 기존 주소 시드 메뉴의 전송 확인에 선택적 JSON 제안 형식을 함께 표시한다. 성공한 로컬 응답이 승인 목록의 주소 하나와 정확한 전체 문단 읽기 형식이면 기존 문단 번호 창의 초깃값으로만 사용한다. 일반 응답은 기존 수동 입력으로 이어진다.

사용자가 별도로 문단 메뉴를 열어 번호를 확인해야만 문단 하나를 로컬에서 읽는다. 최대 4,000 Unicode 스칼라의 평문을 기존 전송 확인에 표시하고 같은 127.0.0.1 목적지·업무·채팅·탭·리비전·원본을 확인한 뒤에만 전송한다. 후속 기회는 일회성이며 도구 실행, 문서 수정, 추가 관찰 및 자동 재계획을 연결하지 않았다. 최종 응답은 기존 로컬 텍스트 디코더를 통과해야 하고, 문단·업무 범위가 달라졌다면 표시하거나 읽기 완료 증거를 만들지 않는다. 일반 로컬 반복의 8회 상한은 그대로다.

격리 Win32 표적은 합성 시드 JSON 응답으로 실제 입력창이 0을 미리 채웠는지 관측한다. 그 전에는 본문 연결이 없어야 하며, 별도 전송 확인 이후 같은 목적지에 문단만 한 번 보낸다. 최종 텍스트와 중복 후속 거절, 원본·본문 버전·업무 채팅 보존을 확인한다. 주소 밖 수동 입력, 원본·탭·채팅 변경 및 전송 취소의 기존 사례도 유지한다.

```powershell
& $libTestExe --exact document_read_loop::tests::seed_proposal_accepts_only_a_single_whole_paragraph_read
& $windowTestExe --exact window::window_model_agent_test::window_local_chat_test::n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. 새 Cargo·링크·HWND 및 실제 로컬 또는 외부 모델 실행은 하지 않았다. 별도 로컬 출력 상한 후보와 합칠 때 공용 요청의 정확 JSON 단언에 양쪽 필드를 유지해야 한다.
