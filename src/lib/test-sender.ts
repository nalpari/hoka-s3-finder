/* eslint-disable @typescript-eslint/no-explicit-any -- 테스트 가짜: 명령 입력을 그대로 기록해 테스트가 필드를 꺼내 본다 */
// 테스트 전용: AWS SDK 클라이언트 대신 명령 이름별로 정해 둔 응답을 차례로 돌려준다(마지막 응답은 반복).
export function fakeSender(script: Record<string, unknown[]>) {
  const sent: { name: string; input: any }[] = [];
  return {
    sent,
    async send(command: any) {
      const name: string = command.constructor.name;
      sent.push({ name, input: command.input });
      const queue = script[name] ?? [];
      const next = queue.length > 1 ? queue.shift() : queue[0];
      if (next instanceof Error) throw next;
      return next;
    },
  };
}

export const awsError = (name: string, extra: object = {}) => Object.assign(new Error(name), { name }, extra);
