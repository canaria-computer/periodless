/**
 * 例で使う勘定科目マスター。
 *
 * IDは `docs/勘定科目一覧/accounts.yaml` の定義から採った正準な十六進表記で
 * ある。実アプリケーションでは、このマスターの代わりにユーザーが選んだ
 * 勘定科目の辞書を用意する。
 */

export interface AccountDefinition {
  account_id: string;
  name: string;
}

export const ACCOUNT_MASTER: readonly AccountDefinition[] = [
  { account_id: "0x1000ffff00010000", name: "現金" },
  { account_id: "0x1000ff0000020000", name: "当座預金" },
  { account_id: "0x1000de0000070000", name: "売掛金" },
  { account_id: "0x10003f0000180000", name: "備品" },
  { account_id: "0x2000ee0000030000", name: "買掛金" },
  { account_id: "0x2000ab00000c0000", name: "所得税預り金" },
  { account_id: "0x3000000000010000", name: "資本金" },
  { account_id: "0x4000000000010000", name: "仕入" },
  { account_id: "0x4000000000040000", name: "給料" },
  { account_id: "0x5000000000010000", name: "売上" },
  { account_id: "0x5000000000030000", name: "受取利息" },
];

/**
 * 科目名から正準な勘定科目IDを引く。
 */
export function account_id_of(name: string): string {
  const account = ACCOUNT_MASTER.find((entry) => entry.name === name);

  if (account === undefined) {
    throw new Error(`勘定科目マスターに「${name}」がありません`);
  }

  return account.account_id;
}

/**
 * 勘定科目IDから科目名を引く。
 */
export function account_name_of(account_id: string): string {
  const account = ACCOUNT_MASTER.find(
    (entry) => entry.account_id === account_id,
  );

  if (account === undefined) {
    throw new Error(`勘定科目マスターに ${account_id} がありません`);
  }

  return account.name;
}
