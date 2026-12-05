/**
 * アウトカムのユニオンを検証するためのヘルパー。
 */

type OutcomeLike = { type: "success" } | { type: "failure"; error: unknown };

/**
 * 成功バリアントを取り出す。失敗であればテストを失敗させる。
 */
export function success_of<O extends OutcomeLike>(
  outcome: O,
): Extract<O, { type: "success" }> {
  if (outcome.type !== "success") {
    throw new Error(
      `成功を期待しましたが失敗しました: ${JSON.stringify(outcome)}`,
    );
  }

  return outcome as Extract<O, { type: "success" }>;
}

/**
 * 失敗バリアントを取り出す。成功であればテストを失敗させる。
 */
export function failure_of<O extends OutcomeLike>(
  outcome: O,
): Extract<O, { type: "failure" }> {
  if (outcome.type !== "failure") {
    throw new Error(
      `失敗を期待しましたが成功しました: ${JSON.stringify(outcome)}`,
    );
  }

  return outcome as Extract<O, { type: "failure" }>;
}
