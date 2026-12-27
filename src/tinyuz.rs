//! Encoder für das offene tinyuz-Format (github.com/sisong/tinyuz), in dem die Lüfter ihre LED-Bilder erwarten.
//! Eigene Umsetzung mit einfacher Greedy-Suche.

use std::collections::HashMap;

// Der Lüfter muss sich so viele Bytes merken können; L-Connect kam im Vergleich mit 3672 aus, also nicht mehr verlangen.
// Lange Treffer und Literale werden vorsorglich geteilt, falls dort nur mit 16 Bit gezählt wird.
const WOERTERBUCH: usize = 3672;
const MAX_LAENGE: usize = 4096;
const MIN_TREFFER: usize = 2;
const MIN_LITERALZEILE: usize = 15;
const GROSSE_POSITION: usize = 2687;

struct Tinyuz {
    aus: Vec<u8>,
    typ_index: usize,
    typ_bits: u32,
    letzte_position: usize,
    nach_literal: bool,
}

pub fn packen(d: &[u8]) -> Vec<u8> {
    let mut t = Tinyuz { aus: (WOERTERBUCH as u32).to_le_bytes().to_vec(), typ_index: 0, typ_bits: 0, letzte_position: 1, nach_literal: false };
    let schluessel = |i: usize| [d[i], d[i + 1], d[i + 2]];
    let mut letzte: HashMap<[u8; 3], Vec<usize>> = HashMap::new();
    let merken = |letzte: &mut HashMap<[u8; 3], Vec<usize>>, i: usize| {
        if i + 2 < d.len() {
            letzte.entry(schluessel(i)).or_default().push(i);
        }
    };
    let (mut start, mut i) = (0, 0);
    while i < d.len() {
        let (mut laenge, mut abstand) = (0, 0);
        if i + 2 < d.len() {
            if let Some(l) = letzte.get(&schluessel(i)) {
                for &p in l.iter().rev().take(64).take_while(|&&p| i - p <= WOERTERBUCH) {
                    let len = (0..MAX_LAENGE.min(d.len() - i)).take_while(|&n| d[p + n] == d[i + n]).count();
                    if len > laenge {
                        (laenge, abstand) = (len, i - p);
                    }
                }
            }
        }
        if laenge < 3 {
            merken(&mut letzte, i);
            i += 1;
            continue;
        }
        t.literale(&d[start..i]);
        t.treffer(laenge, abstand);
        (i..i + laenge).for_each(|n| merken(&mut letzte, n));
        i += laenge;
        start = i;
    }
    t.literale(&d[start..]);
    t.steuercode(3); // Stream-Ende
    t.aus
}

impl Tinyuz {
    fn bit(&mut self, wert: usize) {
        if self.typ_bits == 0 {
            self.typ_index = self.aus.len();
            self.aus.push(0);
        }
        self.aus[self.typ_index] |= (wert << self.typ_bits) as u8;
        self.typ_bits = (self.typ_bits + 1) & 7;
    }

    /// Zahl in Gruppen zu k Datenbits plus Fortsetzungsbit.
    fn zahl(&mut self, v: usize, k: usize) {
        let (mut gruppen, mut versatz) = (1, 0);
        while v - versatz >= 1 << (gruppen * k) {
            versatz += 1 << (gruppen * k);
            gruppen += 1;
        }
        let x = v - versatz;
        for g in (0..gruppen).rev() {
            (0..k).for_each(|b| self.bit(x >> (g * k + b) & 1));
            self.bit((g > 0) as usize);
        }
    }

    fn literale(&mut self, s: &[u8]) {
        for teil in s.chunks(MAX_LAENGE) {
            if teil.len() >= MIN_LITERALZEILE {
                self.steuercode(1);
                self.zahl(teil.len() - MIN_LITERALZEILE, 2);
                self.aus.extend(teil);
            } else {
                for &b in teil {
                    self.bit(1);
                    self.aus.push(b);
                }
            }
            self.nach_literal = true;
        }
    }

    fn treffer(&mut self, laenge: usize, position: usize) {
        let gleich = self.nach_literal && position == self.letzte_position;
        self.bit(0);
        self.zahl(laenge - MIN_TREFFER - (!gleich && position > GROSSE_POSITION) as usize, 1);
        if self.nach_literal {
            self.bit(gleich as usize);
        }
        if !gleich {
            if position < 128 {
                self.aus.push(position as u8);
            } else {
                let t = position - 128;
                self.aus.push((t & 0x7F | 0x80) as u8);
                self.zahl(t >> 7, 2);
            }
        }
        self.nach_literal = false;
        self.letzte_position = position;
    }

    fn steuercode(&mut self, code: usize) {
        self.bit(0);
        self.zahl(code, 1);
        if self.nach_literal {
            self.bit(0);
        }
        self.aus.push(0);
        self.nach_literal = false;
        if code != 1 {
            self.typ_bits = 0;
            self.letzte_position = 1;
        }
    }
}
