#![allow(non_snake_case)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const SCENARIO_SEED: u32 = 0x5EED_2026;

struct WeakRandom {
    state: u32,
}

impl WeakRandom {
    fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    fn next(&mut self, minimum: u64, maximum: u64, step: u64) -> u64 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let slots = (maximum - minimum) / step;
        minimum + (u64::from(self.state) % (slots + 1)) * step
    }
}

struct Scenario {
    number: usize,
    text: String,
}

fn money(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    result
}

fn scenarios() -> Vec<Scenario> {
    let mut random = WeakRandom::new(SCENARIO_SEED);
    let mut scenarios = Vec::new();
    let mut add = |number: usize, text: String| scenarios.push(Scenario { number, text });

    let total = random.next(200_000, 800_000, 1_000);
    let cash = total * random.next(1, 4, 1) / 10;
    add(
        1,
        format!(
            "仕入 {} / 現金 {}\n/ 買掛金 {}\n",
            money(total),
            money(cash),
            money(total - cash)
        ),
    );

    let total = random.next(300_000, 900_000, 1_000);
    let advance = total * random.next(1, 3, 1) / 10;
    add(
        2,
        format!(
            "前受金 {} / 売上 {}\n売掛金 {} /\n",
            money(advance),
            money(total),
            money(total - advance)
        ),
    );

    let amount = random.next(100_000, 400_000, 1_000);
    add(
        3,
        format!(
            "電子記録債権 {} / 売掛金 {}\n",
            money(amount),
            money(amount)
        ),
    );

    let shortage = random.next(3_000, 7_000, 10);
    let communication = random.next(500, 2_500, 10);
    add(
        4,
        format!(
            "通信費 {} / 現金過不足 {}\n雑損 {} /\n",
            money(communication),
            money(shortage),
            money(shortage - communication)
        ),
    );

    let payable = random.next(80_000, 240_000, 1_000);
    add(
        5,
        format!("買掛金 {} / 当座預金 {}\n", money(payable), money(payable)),
    );

    let overdraft = random.next(10_000, 80_000, 1_000);
    add(
        6,
        format!(
            "当座預金 {} / 借入金 {}\n",
            money(overdraft),
            money(overdraft)
        ),
    );

    let building = random.next(5_000_000, 10_000_000, 100_000);
    let commission = building * random.next(2, 5, 1) / 100;
    add(
        7,
        format!(
            "建物 {} / 未払金 {}\n/ 現金 {}\n",
            money(building + commission),
            money(building),
            money(commission)
        ),
    );

    let vehicle = random.next(1_000_000, 2_000_000, 100_000);
    let accumulated = vehicle * random.next(40, 60, 10) / 100;
    let depreciation = vehicle * random.next(10, 20, 5) / 100;
    let gain = random.next(50_000, 200_000, 10_000);
    let sale = vehicle + gain - accumulated - depreciation;
    add(
        8,
        format!(
            "減価償却費 {} / 車両 {}\n減価償却累計額 {} / 固定資産売却益 {}\n未収入金 {} /\n",
            money(depreciation),
            money(vehicle),
            money(accumulated),
            money(gain),
            money(sale)
        ),
    );

    let loan = random.next(400_000, 1_000_000, 10_000);
    let interest = random.next(8_000, 40_000, 1_000);
    add(
        9,
        format!(
            "借入金 {} / 当座預金 {}\n支払利息 {} /\n",
            money(loan),
            money(loan + interest),
            money(interest)
        ),
    );

    let salary = random.next(800_000, 2_000_000, 10_000);
    let social_insurance = salary * 11 / 100;
    let income_tax = salary * 8 / 100;
    add(
        10,
        format!(
            "給料 {} / 社会保険料預り金 {}\n/ 所得税預り金 {}\n/ 現金 {}\n",
            money(salary),
            money(social_insurance),
            money(income_tax),
            money(salary - social_insurance - income_tax)
        ),
    );

    let shares = random.next(100, 300, 10);
    let price = random.next(10_000, 20_000, 1_000);
    let capital = shares * price;
    add(
        11,
        format!("当座預金 {} / 資本金 {}\n", money(capital), money(capital)),
    );

    let telephone = random.next(10_000, 50_000, 1_000);
    let utilities = random.next(8_000, 40_000, 1_000);
    add(
        12,
        format!(
            "通信費 {} / 現金 {}\n水道光熱費 {} /\n",
            money(telephone),
            money(telephone + utilities),
            money(utilities)
        ),
    );

    let rent = random.next(100_000, 300_000, 10_000);
    let deposit = rent / 2;
    add(
        13,
        format!(
            "支払家賃 {} / 現金 {}\n差入保証金 {} /\n",
            money(rent),
            money(rent + deposit),
            money(deposit)
        ),
    );

    let receivable = random.next(100_000, 300_000, 10_000);
    let allowance = receivable * random.next(60, 90, 10) / 100;
    add(
        14,
        format!(
            "貸倒引当金 {} / 売掛金 {}\n貸倒損失 {} /\n",
            money(allowance),
            money(receivable),
            money(receivable - allowance)
        ),
    );

    let subtotal = random.next(200_000, 1_000_000, 10_000);
    let tax = subtotal / 10;
    add(
        15,
        format!(
            "仕入 {} / 買掛金 {}\n仮払消費税 {} /\n",
            money(subtotal),
            money(subtotal + tax),
            money(tax)
        ),
    );

    scenarios
}

fn run_validate(input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_periodless"));
    command
        .args(["validate", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("CLIを起動できる");
    child
        .stdin
        .take()
        .expect("標準入力を取得できる")
        .write_all(input.as_bytes())
        .expect("標準入力へ書き込める");
    child.wait_with_output().expect("CLIの結果を取得できる")
}

#[test]
fn 固定seedで生成した15シナリオをCLIで検証できる() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/scenarios");

    for scenario in scenarios() {
        let fixture_path = fixture_root.join(format!("scenario-{:02}.journal", scenario.number));
        let fixture = std::fs::read_to_string(&fixture_path)
            .expect("生成済みfixtureを読める")
            .replace("\r\n", "\n");
        assert_eq!(fixture, scenario.text, "scenario-{:02}", scenario.number);

        let output = run_validate(&scenario.text);
        assert_eq!(
            output.status.code(),
            Some(0),
            "scenario-{:02}",
            scenario.number
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("検証に成功しました"),
            "scenario-{:02}",
            scenario.number
        );
    }
}
