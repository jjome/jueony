# NR-19 G129 중첩 표와 다음 문단 순서

기준 e094c55d57ad6643d74cd9aef25e6e8ef1c220c4. 기존 단순 표 앞뒤 문단 증거 nr-17-g129-docx-leading-paragraph.md 및 nr-17-g129-docx-trailing-paragraph.md를 확인했다. 이번 사례는 외부 셀이 첫 문단, 내부 1×1 표, 빈 문단, 일반 문단을 순서대로 갖고 옆 셀과 외부 표 다음 문단이 이어지는 경우다. 정상 OpenXML DOCX ZIP에 루트 관계, Content Types, word/document.xml을 넣었다.

8b7a9784 기존 휴대용 jueony-doc.exe를 사용했다. 해당 릴리스와 기준의 docx_copy.rs, temporary_word_reference.rs 및 CLI DOCX 모듈은 Git diff에 차이가 없었다. 새 제품 링크는 하지 않았다.

1. review-docx ordered.docx는 문단 7개와 중첩 표 구조의 평탄화 손실을 보고했다.
2. import-docx --accept-text-loss ordered.docx copy.hwpx <reviewed-sha256>가 새 HWPX를 썼다.
3. convert copy.hwpx copy.hwp 및 convert copy.hwp hwp-readback.hwpx를 실행했다. 각 HWPX의 Contents/section0.xml을 ZIP에서 다시 읽어 표가 없고 직접 소유 본문 문단이 아래 순서와 정확히 일치함을 확인했다.

~~~text
문서 앞
부모 앞
자식 😀

자식 다음
이웃 셀
문서 뒤
~~~

DOCX 원본 SHA-256 a17cf3f4f1149caa62b0c0b678fb75305f9f64e6ba6247838f08ff696dfdeb02 및 첫 HWPX 출력 SHA-256 944a6281ff9e158f525f9a7db0849910b2125600bb47d0ef33eb131826c77117은 전후 일치했다. 결과 로그 SHA-256 47906d8500ebf217910927f96636699408ab3f8658e47e384df83bd42212e701이다. 작업트리의 무시 경로 build/g129-docx-order-e094에 원시 DOCX, 출력과 로그를 보관한다.

이 사례의 지원 범위인 텍스트·빈 문단 순서에서 결함이 재현되지 않아 제품 코드를 수정하지 않았다. 중첩 표 구조와 페이지 나눔 서식은 기존 손실 계약 범위다. 독립 한글 설치, OCR, 전체 릴리스 링크, 고정 엔진 변경은 미실행이다.
