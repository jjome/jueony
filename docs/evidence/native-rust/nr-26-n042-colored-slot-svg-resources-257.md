# NR-26 N042 SVG 리소스 교정 합성 실험

**HWP·HWPX 모두 probe 및 Python 검증 종료 0.** 고정 실험 `0da3288fd75fe43ec97c0408691a483d55c49f92`, 기존 `aa5c7837`의 공식 rhwp 257 `ccf528d99a449241` rlib와 명시 UCRT. rustc 단일 링크 종료 0, Cargo 미실행. 이전 실패와 별도 경로로 양형식에서 `--trial-colored-slot`을 실행했다.

probe는 이전 31개 path를 가시 경로 15개와 참조하는 defs 리소스 경로 16개로 검사했다. 각 형식에서 control·hidden·trial PDF가 생성됐다. 일반 대조 PDF는 기존 파일과 바이트 단위 일치했다. 후보는 가시 이모지 그룹만 균일 비율 0.454189로 5pt 슬롯에 맞췄다. 검색용 글리프는 같은 위치와 CID로 한 번 유지됐다. pypdf 시험은 글리프 연산 여섯 개, 행렬·폰트·CID·ToUnicode, 대상 하나의 `Tr 0→3`만 변경됨을 확인했다. pypdf와 pdfplumber 모두 한 줄 `가😀기존나다`를 추출했고 pdfplumber의 글자 좌표는 세 대조 간 같았다.

Poppler 144·288dpi에서 색 잉크는 각각 x=189–200 및 379–400 슬롯 내부에 있었다. 두 DPI 모두 '기' 픽셀이 hidden과 trial에서 일치했고, 기존 control의 겹침은 반대 대조로 관측됐다. 단일 합성 페이지의 독립 실험 범위다. 제품 내보내기와 실제 뷰어 조작은 실행하지 않았다.

양형식 SHA-256은 control `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`, hidden `719b9f193ac1a64b901b51b5f60c57d148c2461d324f788662e339bd812e134c`, trial `3bbd49ba1804d12ee8b816e8a72615c749433b615255cfbd2ac7006fb52fb077`이었다. 기존 원본·PDF·실험 EXE를 포함한 139개 파일의 전후 지문 변경 0.

원시 경로 `build/nr26/n042-colored-slot-svg-resources-257`. 결과 JSON SHA-256 `7b4893987c7315a3c89b39f8f553e1c83ab39c7010e09f7fb94e674de62e3ac9`.

작업 저장소 `build/nr26/preserved-n042-colored-slot-svg-resources-257`에 결과 PDF·SVG·로그·렌더 57개를 지문 대조 후 보관했다. 같은 폴더의 `detail-control.png`와 `detail-trial.png`는 288 DPI의 동일 좌표를 확대해, 원래 이모지에 가려진 획과 후보에서 보이는 획을 대조한다.
