//! Drosselschutz: volle Kühlung, sobald der Prozessor seine Drosselgrenze erreicht. Er dreht schnell hoch, aber nur
//! langsam und in Stufen wieder herunter, damit die Lüfter nicht ständig auf und ab laufen.

/// So lange muss die Schwelle erreicht sein; kürzere Spitzen zählen nicht.
const AUSLOESEN_S: f64 = 3.0;
/// So weit und so lange muss der Prozessor unter der Schwelle liegen, bevor es zurückgeht.
const KUEHLER_UM: i32 = 15;
const KUEHL_S: f64 = 60.0;
/// Dauer jeder der vier Stufen beim Zurückdrehen
const STUFE_S: f64 = 30.0;
/// Löst der Schutz in dieser Zeit erneut aus, verdoppelt sich die Haltezeit.
const RUECKFALL_S: f64 = 15.0 * 60.0;
const HALTEN_HOECHSTENS_S: f64 = 30.0 * 60.0;

#[derive(Default)]
pub struct Drosselschutz {
    heiss: f64,
    kuehl: f64,
    halten: f64,
    /// Restliche Haltezeit in Sekunden
    pub rest: f64,
    /// 0 = aus, 1 = volle Kühlung, dazwischen beim Zurückdrehen
    pub anteil: f64,
    ruhe: Option<f64>,
}

impl Drosselschutz {
    /// `dt` = Sekunden seit dem letzten Aufruf.
    pub fn schritt(&mut self, temperatur: i32, schwelle: i32, minuten: i32, dt: f64) {
        let hoch = temperatur >= schwelle;
        self.heiss = if hoch { self.heiss + dt } else { 0.0 };
        self.kuehl = if temperatur <= schwelle - KUEHLER_UM { self.kuehl + dt } else { 0.0 };
        self.ruhe = self.ruhe.map(|r| r + dt);

        if self.heiss >= AUSLOESEN_S {
            if self.anteil < 1.0 {
                let rueckfall = self.anteil > 0.0 || self.ruhe.is_some_and(|r| r < RUECKFALL_S);
                self.halten = if rueckfall { (self.halten * 2.0).min(HALTEN_HOECHSTENS_S) } else { minuten as f64 * 60.0 };
            }
            (self.anteil, self.rest, self.ruhe) = (1.0, self.halten, None);
        } else if self.anteil == 1.0 {
            self.rest = (self.rest - dt).max(0.0);
            if self.rest == 0.0 && self.kuehl >= KUEHL_S {
                (self.anteil, self.kuehl) = (0.75, 0.0);
            }
        } else if self.anteil > 0.0 && self.kuehl >= STUFE_S {
            self.kuehl = 0.0;
            self.anteil -= 0.25;
            if self.anteil == 0.0 {
                self.ruhe = Some(0.0);
            }
        }
    }

    /// Hebt einen Sollwert um den Anteil in Richtung des Höchstwerts an.
    pub fn anheben(&self, soll: i32, hoechstens: i32) -> i32 {
        soll.max(soll + ((hoechstens - soll) as f64 * self.anteil).round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lauf(d: &mut Drosselschutz, t: i32, sekunden: i32) {
        (0..sekunden).for_each(|_| d.schritt(t, 90, 5, 1.0));
    }

    #[test]
    fn spitzen_und_89_grad_loesen_nicht_aus() {
        let mut d = Drosselschutz::default();
        for _ in 0..50 {
            lauf(&mut d, 91, 2);
            lauf(&mut d, 80, 3);
        }
        lauf(&mut d, 89, 600);
        assert_eq!(d.anteil, 0.0);
        lauf(&mut d, 90, 3);
        assert_eq!((d.anteil, d.anheben(1200, 2150), d.anheben(60, 100)), (1.0, 2150, 100));
    }

    #[test]
    fn haelt_und_dreht_in_stufen_zurueck() {
        let mut d = Drosselschutz::default();
        lauf(&mut d, 90, 3);
        lauf(&mut d, 70, 299);
        assert_eq!(d.anteil, 1.0);
        lauf(&mut d, 80, 3600); // noch nicht kühl genug
        assert_eq!(d.anteil, 1.0);
        lauf(&mut d, 74, 60);
        assert_eq!(d.anteil, 0.75);
        lauf(&mut d, 74, 89);
        assert_eq!(d.anteil, 0.25);
        lauf(&mut d, 74, 1);
        assert_eq!((d.anteil, d.anheben(1200, 2150)), (0.0, 1200));
    }

    #[test]
    fn rueckfall_verlaengert_statt_zu_pendeln() {
        let mut d = Drosselschutz::default();
        let (mut wechsel, mut vorher) = (0, 0.0);
        // Schlimmster Fall: immer sofort wieder heiß, sobald der Schutz ganz aus ist
        for _ in 0..4 * 3600 {
            d.schritt(if d.anteil == 0.0 { 92 } else { 60 }, 90, 5, 1.0);
            wechsel += (d.anteil == 1.0 && vorher < 1.0) as i32;
            vorher = d.anteil;
        }
        assert!(wechsel <= 10, "{wechsel} Mal hochgedreht in vier Stunden");
        assert_eq!(d.halten, 1800.0);
    }
}
