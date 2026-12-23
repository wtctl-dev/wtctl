/// Lines up the columns of `rows`. The first column is a mark of one character. A column
/// without any text is left out, and no line ends in spaces.
pub(super) fn table<const N: usize>(rows: &[[String; N]]) -> String {
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max();
    let widths: Vec<_> = (1..N)
        .filter_map(|column| Some((column, width(column)?)))
        .filter(|(_, width)| *width > 0)
        .collect();
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            let cells = widths.iter().map(|&(column, width)| {
                let cell = &row[column];
                format!("{cell:<width$}")
            });
            let line = format!("{:<1} {}", row[0], cells.collect::<Vec<_>>().join("  "));
            line.trim_end().to_owned()
        })
        .collect();
    lines.join("\n")
}
