//! Why nonfic selects one shared set of rows: reducing each series on its own
//! can make two lines cross that never did.

mod oracle;

use oracle::rises_above;

const X: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];

/// The middle row that Largest Triangle Three Buckets keeps when reducing five
/// equally spaced rows to three, with ties going to the earliest row.
fn lttb_middle(y: &[f64; 5]) -> usize {
    let area = |i: usize| (4.0 * (y[i] - y[0]) - i as f64 * (y[4] - y[0])).abs();
    (1..4).fold(1, |best, i| if area(i) > area(best) { i } else { best })
}

#[test]
fn independent_lttb_makes_ordered_lines_cross() {
    let a = [0.0, 6.0, 1.0, 9.0, 9.0];
    let b = [3.0, 8.0, 3.0, 11.0, 11.0];
    assert!(!rises_above(&X, &a, &[0, 1, 2, 3, 4], &b, &[0, 1, 2, 3, 4]));

    let (a_mid, b_mid) = (lttb_middle(&a), lttb_middle(&b));
    assert_eq!((a_mid, b_mid), (1, 2));
    assert!(rises_above(&X, &a, &[0, a_mid, 4], &b, &[0, b_mid, 4]));

    for shared in [a_mid, b_mid] {
        assert!(!rises_above(&X, &a, &[0, shared, 4], &b, &[0, shared, 4]));
    }
}

/// Every pair of five-row series with integer values where `a < b` on each row.
#[test]
fn shared_rows_never_reverse_strict_order() {
    let pairs: Vec<(f64, f64)> = (0..5)
        .flat_map(|lo| (lo + 1..5).map(move |hi| (lo as f64, hi as f64)))
        .collect();
    let (mut cases, mut independent, mut shared) = (0, 0, 0);
    for code in 0..pairs.len().pow(5) {
        let mut a = [0.0; 5];
        let mut b = [0.0; 5];
        for (row, (a_row, b_row)) in a.iter_mut().zip(&mut b).enumerate() {
            (*a_row, *b_row) = pairs[code / pairs.len().pow(row as u32) % pairs.len()];
        }
        cases += 1;
        if rises_above(
            &X,
            &a,
            &[0, lttb_middle(&a), 4],
            &b,
            &[0, lttb_middle(&b), 4],
        ) {
            independent += 1;
        }
        if (1..4).any(|m| rises_above(&X, &a, &[0, m, 4], &b, &[0, m, 4])) {
            shared += 1;
        }
    }
    assert_eq!((cases, independent, shared), (100_000, 7_672, 0));
}
