/**
 * 1銭単位の金額を表示用の文字列へ整形する。
 *
 * 金額はJavaScriptの安全な整数範囲（±2^53-1銭）に収まっていることを前提と
 * する。バインディングはこの範囲を超える金額を `number_out_of_range` として
 * 拒否するため、ここで扱う値は常に正確である。
 */

/**
 * 金額を `1,234` や `1,234.50` の形式で整形する。
 */
export function format_yen_of(amount_sen: number): string {
  const negative = amount_sen < 0;
  const absolute = Math.abs(amount_sen);
  const yen = Math.trunc(absolute / 100);
  const sen = absolute % 100;
  const grouped = yen.toLocaleString("en-US");
  const fraction = sen === 0 ? "" : `.${sen.toString().padStart(2, "0")}`;

  return `${negative ? "-" : ""}${grouped}${fraction}`;
}
