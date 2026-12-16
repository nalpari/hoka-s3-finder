# QD ↔ PRD 환경 전환 설계 (2026-12-16)

## 왜

QD 버킷은 QD와 QA가 같이 쓴다. 운영(PRD) 파일도 같은 앱에서 보려고 한 번의 SSO 로그인으로 QD와 PRD를 오가게 한다. PRD에 있다는 걸 바로 알도록 화면 색을 바꾼다.

## 확인한 사실 (2026-12-16, 조회만)

- SSO 로그인 하나로 두 계정에 들어간다. 역할은 둘 다 `3Top-CustomAccess`.
  - `hoka-qd` 874927897637: `hoka-qd-contents`, `hoka-qd-interface-data`
  - `hoka-prd` 520183116823: `hoka-prd-contents`, `hoka-prd-interface-data`, `hoka-stg-contents`
- QA 전용 계정·버킷은 없다(`hoka-qa-*` 이름은 S3 전체에서 404).
- PRD 역할의 쓰기 권한과 PRD 공개 주소는 확인하지 않았다.

## 정한 것

- 상단 버킷 선택 왼쪽에 `QD | PRD` 전환. 켤 때는 늘 QD, 마지막 선택은 기억하지 않는다.
- 다시 로그인하지 않는다. 버킷 이름이 어느 계정인지 정하므로, Rust가 버킷으로 계정을 찾아 그 계정의 역할 자격 증명을 받는다(계정별 캐시).
- PRD 쓰기는 QD와 같다: `*-contents`(stg 포함)는 쓰기, `*-interface-data`는 읽기 전용. 앱은 config의 `writable`만 보고, 실제 권한은 IAM이 정한다.
- PRD 테마: Oracle EBS 풍 — 스틸 블루 상단 바(`#5a7dab` 무렵)·흰 글자, 연한 푸른 회색 바탕(`#dfe7f1`), 흰 입력칸·푸른 회색 테두리, 선택 줄 연노랑(`#ffffc0`), 빨간 `PRD` 표시.
- PRD에선 라이트·다크 버튼을 숨기고 창 제목 표시줄은 라이트. QD로 오면 저장된 테마로 돌아간다.
- 액세스 키 로그인엔 전환을 보이지 않는다(지금처럼 키가 보는 버킷 전부).
- PRD 공개 주소는 모르므로 `publicBaseUrl` 없이 둔다(공개 URL 복사 버튼이 없고 CSV의 공개 URL 칸도 빈다).
- `config.json`은 빌드 때 들어가므로 새 릴리즈(0.5.0)가 필요하다.

## 방법

1. **버킷→계정 (고름)**: `config.json`을 환경 목록(`envs: [{name, accountId, buckets}]`)으로 바꾸고, Rust는 버킷 이름으로 환경을 찾는다. 명령 인자·상태를 늘리지 않는다.
2. 현재 환경을 Rust 상태에 두고 `set_env` 명령으로 바꾸기: 프런트와 Rust 상태가 어긋날 수 있고 명령이 하나 는다.
3. 환경마다 다른 SSO 로그인: 로그인을 두 번 해야 해서 뺐다.

## 하지 않는 것

QA 환경, 마지막 환경 기억, PRD 전용 확인 창, PRD 공개 주소.
