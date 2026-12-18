use core::fmt::{Display, Formatter, Result as FormatResult};

/// 勘定科目IDの構築時に違反した不変条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountIdError {
    /// 勘定区分が `0001`（資産）〜`0110`（評価勘定科目）のいずれでもない。
    UndefinedCategory { category: u8 },
    /// 将来予約ビット（bit 59..=48 または bit 15..=0）が非ゼロである。
    ReservedBitsSet,
}

impl Display for AccountIdError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            AccountIdError::UndefinedCategory { category } => {
                write!(
                    formatter,
                    "勘定区分 {category:#06b} は定義済みの区分ではありません"
                )
            }
            AccountIdError::ReservedBitsSet => {
                write!(formatter, "将来予約ビットが非ゼロです")
            }
        }
    }
}

impl core::error::Error for AccountIdError {}

/// 勘定科目ID。`account-id-encoding` 仕様のビットレイアウトに従う64bit整数。
///
/// 上位4ビット（bit 63..=60）が勘定区分、bit 47..=32 が流動性スコア、
/// bit 31..=16 が基底勘定科目番号であり、将来予約ビット（bit 59..=48・
/// bit 15..=0）はすべてゼロでなければならない。定義済みの勘定科目IDは
/// `docs/勘定科目一覧/accounts.yaml` を参照のこと。
///
/// # Examples
///
/// ```
/// use periodless_core::AccountId;
///
/// let 現金 = AccountId::new(0x1000_FFFF_0001_0000)?;
///
/// assert_eq!(現金.as_u64(), 0x1000_FFFF_0001_0000);
/// # Ok::<(), periodless_core::AccountIdError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(u64);

impl AccountId {
    /// 勘定区分・流動性スコア・基底勘定科目番号・予約ビットの配置に従い、
    /// 64bit整数から勘定科目IDを構築する。
    ///
    /// 検証内容は `account-id-encoding` 仕様による:
    ///
    /// - 勘定区分（`id >> 60`）が `0b0001`（資産）〜`0b0110`（評価勘定科目）である
    /// - 将来予約ビット（bit 59..=48 および bit 15..=0）がすべてゼロである
    ///
    /// # Errors
    ///
    /// 勘定区分が未定義である場合に [`AccountIdError::UndefinedCategory`]、
    /// 予約ビットが非ゼロである場合に [`AccountIdError::ReservedBitsSet`] を返す。
    ///
    /// # Examples
    ///
    /// ```
    /// use periodless_core::AccountId;
    ///
    /// let 現金 = AccountId::new(0x1000_FFFF_0001_0000)?;
    /// let 売上 = AccountId::new(0x5000_0000_0001_0000)?;
    ///
    /// assert!(現金.as_u64() < 売上.as_u64());
    /// # Ok::<(), periodless_core::AccountIdError>(())
    /// ```
    pub fn new(id: u64) -> Result<Self, AccountIdError> {
        let category = (id >> 60) as u8;

        if !(1..=0b0110).contains(&category) {
            return Err(AccountIdError::UndefinedCategory { category });
        }

        if id >> 48 & 0x0FFF != 0 || id & 0xFFFF != 0 {
            return Err(AccountIdError::ReservedBitsSet);
        }

        Ok(Self(id))
    }

    /// 現金。
    #[cfg(test)]
    pub(crate) const CASH: Self = Self(0x1000_FFFF_0001_0000);
    /// 当座預金。
    pub(crate) const CHECKING_ACCOUNT: Self = Self(0x1000_FF00_0002_0000);
    /// 普通預金。
    #[cfg(test)]
    pub(crate) const ORDINARY_DEPOSIT: Self = Self(0x1000_FE00_0003_0000);
    /// 受取手形。
    pub(crate) const NOTES_RECEIVABLE: Self = Self(0x1000_E000_0005_0000);
    /// 電子記録債権。
    pub(crate) const ELECTRONICALLY_RECORDED_MONETARY_CLAIMS: Self = Self(0x1000_DF00_0006_0000);
    /// 売掛金。
    pub(crate) const ACCOUNTS_RECEIVABLE: Self = Self(0x1000_DE00_0007_0000);
    /// クレジット売掛金。
    pub(crate) const CREDIT_ACCOUNTS_RECEIVABLE: Self = Self(0x1000_DD00_0008_0000);
    /// 商品（繰越商品を含む）。
    pub(crate) const MERCHANDISE: Self = Self(0x1000_C000_0009_0000);
    /// 貯蔵品。
    pub(crate) const SUPPLIES: Self = Self(0x1000_BF00_000A_0000);
    /// 前払費用。
    pub(crate) const PREPAID_EXPENSES: Self = Self(0x1000_9F00_000C_0000);
    /// 未収収益。
    pub(crate) const ACCRUED_REVENUES: Self = Self(0x1000_9E00_000D_0000);
    /// 仮払法人税等。
    pub(crate) const PREPAID_INCOME_TAXES: Self = Self(0x1000_9600_0015_0000);
    /// 仮払消費税。
    pub(crate) const SUSPENSE_CONSUMPTION_TAX_PAID: Self = Self(0x1000_9500_0016_0000);
    /// 備品。
    #[cfg(test)]
    pub(crate) const EQUIPMENT: Self = Self(0x1000_3F00_0018_0000);
    /// 当座借越。
    pub(crate) const BANK_OVERDRAFT: Self = Self(0x2000_D000_0004_0000);
    /// 借入金。
    #[cfg(test)]
    pub(crate) const LOANS_PAYABLE: Self = Self(0x2000_CF00_0005_0000);
    /// 未払金。
    #[cfg(test)]
    pub(crate) const ACCOUNTS_PAYABLE_OTHER: Self = Self(0x2000_B000_0007_0000);
    /// 未払費用。
    pub(crate) const ACCRUED_EXPENSES: Self = Self(0x2000_AF00_0008_0000);
    /// 前受収益。
    pub(crate) const UNEARNED_REVENUES: Self = Self(0x2000_A900_000E_0000);
    /// 仮受消費税。
    pub(crate) const SUSPENSE_CONSUMPTION_TAX_RECEIVED: Self = Self(0x2000_A700_0010_0000);
    /// 未払消費税。
    pub(crate) const CONSUMPTION_TAX_PAYABLE: Self = Self(0x2000_A600_0011_0000);
    /// 未払法人税等。
    pub(crate) const INCOME_TAXES_PAYABLE: Self = Self(0x2000_A500_0012_0000);
    /// 仕入。
    pub(crate) const PURCHASES: Self = Self(0x4000_0000_0001_0000);
    /// 給料。
    pub(crate) const SALARIES_EXPENSES: Self = Self(0x4000_0000_0004_0000);
    /// 消耗品費。
    pub(crate) const SUPPLIES_EXPENSES: Self = Self(0x4000_0000_0008_0000);
    /// 支払家賃。
    pub(crate) const RENT_EXPENSES: Self = Self(0x4000_0000_000A_0000);
    /// 支払保険料。
    pub(crate) const INSURANCE_EXPENSES: Self = Self(0x4000_0000_000B_0000);
    /// 減価償却費。
    pub(crate) const DEPRECIATION_EXPENSES: Self = Self(0x4000_0000_000F_0000);
    /// 貸倒引当金繰入。
    pub(crate) const PROVISION_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS: Self =
        Self(0x4000_0000_0010_0000);
    /// 支払利息。
    pub(crate) const INTEREST_EXPENSES: Self = Self(0x4000_0000_0012_0000);
    /// 雑損。
    pub(crate) const MISCELLANEOUS_LOSS: Self = Self(0x4000_0000_0013_0000);
    /// 法人税、住民税及び事業税（法人税等）。
    pub(crate) const INCOME_TAXES: Self = Self(0x4000_0000_0015_0000);
    /// 受取利息。
    pub(crate) const INTEREST_INCOME: Self = Self(0x5000_0000_0003_0000);
    /// 受取地代。
    pub(crate) const RENT_INCOME: Self = Self(0x5000_0000_0004_0000);
    /// 貸倒引当金戻入。
    pub(crate) const REVERSAL_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS: Self =
        Self(0x5000_0000_0006_0000);
    /// 雑益。
    pub(crate) const MISCELLANEOUS_INCOME: Self = Self(0x5000_0000_0007_0000);
    /// 貸倒引当金。
    pub(crate) const ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS: Self = Self(0x6000_0000_0001_0000);
    /// 減価償却累計額。
    pub(crate) const ACCUMULATED_DEPRECIATION: Self = Self(0x6000_0000_0002_0000);
    /// 現金過不足。
    pub(crate) const CASH_OVER_AND_SHORT: Self = Self(0x6000_0000_0003_0000);

    /// 保持する64bit整数値。
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 有効な勘定科目IDは受理される() -> Result<(), AccountIdError> {
        AccountId::new(0x1000_FFFF_0001_0000)?;
        AccountId::new(0x2000_F000_0001_0000)?;
        AccountId::new(0x3000_0000_0001_0000)?;
        AccountId::new(0x4000_0000_0001_0000)?;
        AccountId::new(0x5000_0000_0001_0000)?;
        AccountId::new(0x6000_0000_0001_0000)?;

        Ok(())
    }

    #[test]
    fn 未定義の勘定区分は拒否される() {
        assert_eq!(
            AccountId::new(0),
            Err(AccountIdError::UndefinedCategory { category: 0 })
        );
        assert_eq!(
            AccountId::new(0b0111 << 60),
            Err(AccountIdError::UndefinedCategory { category: 0b0111 })
        );
        assert_eq!(
            AccountId::new(u64::MAX),
            Err(AccountIdError::UndefinedCategory { category: 0b1111 })
        );
    }

    #[test]
    fn 予約ビットが非ゼロのIDは拒否される() {
        let 予約ビット1が立った現金 = 0x1001_FFFF_0001_0000;

        assert_eq!(
            AccountId::new(予約ビット1が立った現金),
            Err(AccountIdError::ReservedBitsSet)
        );

        let 予約ビット2が立った現金 = 0x1000_FFFF_0001_0001;

        assert_eq!(
            AccountId::new(予約ビット2が立った現金),
            Err(AccountIdError::ReservedBitsSet)
        );
    }

    #[test]
    fn 値の大きさは勘定区分の順序に従う() -> Result<(), AccountIdError> {
        let 現金 = AccountId::new(0x1000_FFFF_0001_0000)?;
        let 売上 = AccountId::new(0x5000_0000_0001_0000)?;

        assert!(現金 < 売上);

        Ok(())
    }

    #[test]
    fn 定義済みの標準科目のIDはすべて構築時の検証を通る() {
        let 標準科目 = [
            AccountId::CASH,
            AccountId::CHECKING_ACCOUNT,
            AccountId::ORDINARY_DEPOSIT,
            AccountId::NOTES_RECEIVABLE,
            AccountId::ELECTRONICALLY_RECORDED_MONETARY_CLAIMS,
            AccountId::ACCOUNTS_RECEIVABLE,
            AccountId::CREDIT_ACCOUNTS_RECEIVABLE,
            AccountId::MERCHANDISE,
            AccountId::SUPPLIES,
            AccountId::PREPAID_EXPENSES,
            AccountId::ACCRUED_REVENUES,
            AccountId::PREPAID_INCOME_TAXES,
            AccountId::SUSPENSE_CONSUMPTION_TAX_PAID,
            AccountId::EQUIPMENT,
            AccountId::BANK_OVERDRAFT,
            AccountId::LOANS_PAYABLE,
            AccountId::ACCOUNTS_PAYABLE_OTHER,
            AccountId::ACCRUED_EXPENSES,
            AccountId::UNEARNED_REVENUES,
            AccountId::SUSPENSE_CONSUMPTION_TAX_RECEIVED,
            AccountId::CONSUMPTION_TAX_PAYABLE,
            AccountId::INCOME_TAXES_PAYABLE,
            AccountId::PURCHASES,
            AccountId::SALARIES_EXPENSES,
            AccountId::SUPPLIES_EXPENSES,
            AccountId::RENT_EXPENSES,
            AccountId::INSURANCE_EXPENSES,
            AccountId::DEPRECIATION_EXPENSES,
            AccountId::PROVISION_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS,
            AccountId::INTEREST_EXPENSES,
            AccountId::MISCELLANEOUS_LOSS,
            AccountId::INCOME_TAXES,
            AccountId::INTEREST_INCOME,
            AccountId::RENT_INCOME,
            AccountId::REVERSAL_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS,
            AccountId::MISCELLANEOUS_INCOME,
            AccountId::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS,
            AccountId::ACCUMULATED_DEPRECIATION,
            AccountId::CASH_OVER_AND_SHORT,
        ];

        for 科目 in 標準科目 {
            assert_eq!(
                AccountId::new(科目.as_u64()),
                Ok(科目),
                "{:#018x}",
                科目.as_u64()
            );
        }
    }
}
