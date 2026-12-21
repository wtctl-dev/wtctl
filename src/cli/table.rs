/// Lines up the columns of `rows`. The first column is a mark of one character,
/// and the last one is not padded.
pub(super) fn table<const N: usize>(rows: &[[String; N]]) -> String {
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max();
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            let cells = row.iter().enumerate().skip(1).map(|(column, cell)| {
                let width = if column + 1 == N {
                    0
                } else {
                    width(column).unwrap_or(0)
                };
                format!("{cell:<width$}")
            });
            let line = format!("{:<1} {}", row[0], cells.collect::<Vec<_>>().join("  "));
            line.trim_end().to_owned()
        })
        .collect();
    lines.join("\n")
}
