# NR-11 N011 문단 스타일 가져오기

`Jueony::import_paragraph_style(target_version, source_bytes, source_style_id, name)`는 HWP/HWPX 원본에서 문단 스타일 하나를 읽고 대상의 새 선언 ID와 리비전을 반환한다. 대상 버전을 먼저 검사한다. 대상에 같은 이름이 있거나 원본 선언 ID가 유효하지 않으면 편집을 거절한다.

대상에 이미 있는 선언 중 언어별 글꼴 레코드와 일치하는 정의를 찾아 참조 ID를 바꾼다. 탭 정의도 같은 방식으로 매핑한 뒤, 매핑된 참조를 포함하는 기존 문단·글자 모양을 찾아 새 스타일에 연결한다. 테두리 참조는 같은 ID의 이미지 없는 레코드가 일치해야 한다. 가져오기는 정의 한 개를 추가하는 편집이며 현재 본문과 직접 서식에 적용하는 작업은 기존 스타일 포트에서 별도로 실행한다.

현재 검증 범위는 HWP→HWP 및 HWPX→HWPX다. 일치하는 리소스가 없거나 번호·글머리표, 임베디드 글꼴, 이미지 테두리가 필요한 정의는 거절한다. 새 리소스 복사, 교차 형식 호환성 검증, 스타일 내보내기, Win32 가져오기 메뉴는 후속 범위다. 메뉴 소비자는 원본 파일 바이트와 저장된 문단 스타일 ID, 사용자 지정 이름, 캡처한 대상 버전을 전달한다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --test native_paragraph_style_import
```

기존 고정 Windows GNU 엔진과 의존성 캐시로 현재 소스를 직접 빌드했다. `build/rhwp-wrap/style-import-wrapper-tests.exe paragraph_alignment --nocapture` **9건 통과**. 한글 글꼴, 탭, 문단·글자 모양 ID가 충돌하는 대상을 두 형식에서 저장·재열어 참조를 확인했다. 없는 글꼴과 중복 이름 거절 뒤 대상 리소스 상태가 같았다.

`build/rhwp-wrap/style-import-editor-tests.exe --nocapture` **1건 통과**. 각 형식에서 원본 선언 ID 및 오래된 대상 리비전 거절, 새 선언 적용과 기존 정렬·부분 밑줄 유지, Undo 후 편집 직전 내보내기 바이트와 일치, Redo 후 선언 복구를 검사했다.

## 기존 Win32 생성→적용 인계

생성 메뉴 후보 `74d74d19`와 독립 팝업 검수 `1b904136`의 결과는 생성 증거 문서에 있다. 취소, 잘못된 이름 및 중복, 팝업 도중 대상 범위 변경, 잘못된 선언 ID, 오래된 리비전에서 리비전 또는 이력의 무변경을 검사했다. 실제 팝업으로 새 스타일을 다른 문단에 연결한 뒤 양형식 재열기와 두 단계 Undo/Redo를 검사했다. N011 포트에는 Win32 명령 ID를 배정하지 않았다. [생성·팝업 증거](nr-11-create-paragraph-style.md)
