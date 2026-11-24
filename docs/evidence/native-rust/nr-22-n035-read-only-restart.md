# NR-22 N035 · 읽기 전용 프로필과 프로세스 재시작

기준은 19c809bdc76e0396182d10ac86b4c2ee29db8c09다. 합성 프로필의 workspaces.json과 workspaces.lock을 읽기 공유 전용 핸들로 유지했다. 파일 쓰기 열기와 업무명 수정이 실제로 거절된 상태에서도 선택 자료를 검색했다. 같은 프로세스에서 32회 반복 검색한 후 원문 변경과 동일 바이트·다른 파일 ID 교체를 재현했다. 이전 인용은 철회됐고 이웃 인용과 자료 이름은 유지됐다.

프로필을 닫은 사이 선택 HWP를 다시 변경하고 이웃 HWPX를 삭제했다. 새 Windows 자식 프로세스에서 같은 프로필을 열어 선택 경로만 새로 조회했다. 현재 원문만 반환되고 초기 값과 삭제된 이웃 표식의 검색 결과는 없었다. 업무명, 리비전 및 저장 프로필 바이트를 대조했다. 참조 색인에는 별도 태그 모델이 없어 업무명·자료명과 합성 표식을 보존 검사의 기준으로 썼다.

공식 준비 엔진 14adbbf83c779371의 패치 255개와 오프라인 캐시 SHA-256을 대조했다. Windows GNU Rust 1.93.1로 현재 래퍼·라이브러리·검색창 표적만 빌드했다.

    build/nr22-n035-read-only-restart/n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

11건 통과. 로그 build/nr22-n035-read-only-restart/test.log · SHA-256 241B848B80FB9D50DA5C9545DBD553217689C8AF5A58E8B5C6B6CDC8D7E29A43.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_read_only_profile_revalidates_after_repeated_searches_and_process_restart -- --test-threads=1 --nocapture

제품 코드 변경은 없다. 장시간 경과 대신 반복 검색을 사용했다. 재시작은 표적 바이너리의 별도 프로세스에서 재현했다. 전체 앱 재실행, 실제 ACL 변경, 자동 폴더 감시와 외부 호출은 범위 밖이다.
