# NR-19 G129 단일 DOCX 십진 목록 표시 번호 후보

기준 02cceefb03be4093249b834f51c2cdedea11e0d8. 본문에 일반 문단 한 개만 있고 명시 수준 0과 양수 numId가 선언된 일반 DOCX를 대상으로 한다. 내부 번호 관계, 번호 콘텐츠 타입, 연결된 단일 정의와 단일 인스턴스, 수준 0, 명시 시작값, decimal, 공백 suffix 및 %1. 형식을 모두 확인한다. 덮어쓰기, 다중 수준·문단, 스타일 상속 등 다른 구조는 기존 상세 손실 고지로 돌아간다. 확인한 번호만 리터럴 텍스트로 삽입하고 검토에서 목록 구조 손실을 알린다. 공개 losses와 DOCX 원본 해시 승인은 그대로다.

빌드 경로 build/g129-decimal-02ccee의 numbered.docx는 시작값 7, unsupported.docx는 시작 덮어쓰기 9, literal.docx는 기존 변환기의 텍스트 대조다. 8b7a9784 기존 CLI로 세 파일을 승인 저장하고 HWPX XML을 재열었다. 번호 정의가 있는 두 파일의 기존 결과는 Item Alpha였고 리터럴 대조는 7. Item Alpha였다. 세 원본 SHA-256을 유지했다. readback.log SHA-256 6e488720d97241d426e39c552994c97d340f186967113547b7aa3af1b29954f4.

실제 후보 Reviewed::load, Word XML 파서, 검토 출력과 기존 번호 고지 단위 시험은 준비된 Windows 캐시로 rustc --test --emit metadata를 통과했다. exact explicit_single_decimal_label_reopens_as_text_and_override_falls_back 회귀는 정상 및 덮어쓰기의 경우를 등록했다. 새 Rust 링크 보류로 후보의 실제 저장·재열기 시험은 미실행이다. 기존 CLI 리터럴 대조는 그 시험의 결과를 대신하지 않는다. GUI, 전체 앱 링크, 고정 엔진·원격 변경은 미실행이다.
