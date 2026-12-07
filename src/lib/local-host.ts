// 서버는 127.0.0.1에서만 열지만, DNS 리바인딩(공격자 도메인을 127.0.0.1로 가리킴)이면 브라우저가
// 다른 도메인 이름으로 들어와 Origin·Host 검사를 함께 통과한다. 그래서 Host 이름 자체가 이 PC인지 본다.
const LOCAL_NAMES = ['127.0.0.1', 'localhost', '[::1]'];

export function isLocalHost(host: string | null): boolean {
  if (!host) return false;
  const name = host.toLowerCase().replace(/:\d+$/, '');
  return LOCAL_NAMES.includes(name);
}
