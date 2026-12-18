use crate::amount::Amount;

use super::ClosingError;

/// 1円未満を切り捨てて整数円にする（銭単位）。
pub(super) fn truncate_to_yen(sen: i128) -> i128 {
    sen - sen % 100
}

/// 銭単位の金額に割合（分子 ÷ 分母）を掛け、割り切れないことで生じる1銭未満の
/// 端数を切り捨てた額（銭単位）を返す。金額と分子は0以上、分母は正でなければ
/// ならない。
pub(super) fn scale_sen(
    sen: i128,
    numerator: i128,
    denominator: i128,
) -> Result<i128, ClosingError> {
    if denominator <= 0 || numerator < 0 || sen < 0 {
        return Err(ClosingError::Overflow);
    }

    sen.checked_mul(numerator)
        .map(|product| product / denominator)
        .ok_or(ClosingError::Overflow)
}

/// 按分で決まる整理額を返す。銭単位の金額に割合（分子 ÷ 分母）を掛け、まず
/// 1銭未満を切り捨て、最後に1円未満を切り捨てて整数円の金額とする。
pub(super) fn prorated_yen(
    amount_sen: i128,
    numerator: i128,
    denominator: i128,
) -> Result<Amount, ClosingError> {
    let scaled = scale_sen(amount_sen, numerator, denominator)?;

    let sen = i64::try_from(truncate_to_yen(scaled)).map_err(|_| ClosingError::Overflow)?;

    Amount::new(sen).map_err(|_| ClosingError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 見積額の端数の切り捨て() -> Result<(), ClosingError> {
        let 見積額 = prorated_yen(333_333 * 100, 1, 40)?;

        assert_eq!(見積額.as_sen(), 8_333 * 100);

        Ok(())
    }

    #[test]
    fn 減価償却の端数の切り捨て() -> Result<(), ClosingError> {
        let 償却額 = prorated_yen(1_000_000 * 100, 12, 84)?;

        assert_eq!(償却額.as_sen(), 142_857 * 100);

        Ok(())
    }

    #[test]
    fn 按分の算術オーバーフローは違反になる() {
        assert_eq!(
            prorated_yen(i128::from(i64::MAX), 2, 1),
            Err(ClosingError::Overflow)
        );
        assert_eq!(scale_sen(i128::MAX, 2, 1), Err(ClosingError::Overflow));
        assert_eq!(prorated_yen(100, 1, 0), Err(ClosingError::Overflow));
        assert_eq!(
            scale_sen(i128::from(i64::MAX) * 2, 1, 1),
            Ok(i128::from(i64::MAX) * 2)
        );
        assert_eq!(scale_sen(-1, 1, 1), Err(ClosingError::Overflow));
        assert_eq!(scale_sen(100, -1, 1), Err(ClosingError::Overflow));
    }

    #[test]
    fn 途中の1銭未満は切り捨てられる() -> Result<(), ClosingError> {
        assert_eq!(scale_sen(100, 1, 3)?, 33);
        assert_eq!(scale_sen(200, 1, 3)?, 66);
        assert_eq!(scale_sen(100, 2, 3)?, 66);
        assert_eq!(scale_sen(0, 1, 3)?, 0);
        assert_eq!(scale_sen(100, 0, 3)?, 0);

        Ok(())
    }

    #[test]
    fn 整数円への切り捨て() {
        assert_eq!(truncate_to_yen(100), 100);
        assert_eq!(truncate_to_yen(199), 100);
        assert_eq!(truncate_to_yen(99), 0);
        assert_eq!(truncate_to_yen(0), 0);
    }
}
