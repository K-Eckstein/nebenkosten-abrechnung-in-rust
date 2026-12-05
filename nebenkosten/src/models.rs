use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AllocationKey {
    #[default]
    Area,
    Persons,
    Units,
    Consumption,
    Days,
    AreaXPersons,
    CustomSplit,
    AreaShare,
}

impl AllocationKey {
    pub fn as_str(&self) -> &'static str {
        match self {
            AllocationKey::Area => "area",
            AllocationKey::Persons => "persons",
            AllocationKey::Units => "units",
            AllocationKey::Consumption => "consumption",
            AllocationKey::Days => "days",
            AllocationKey::AreaXPersons => "area_x_persons",
            AllocationKey::CustomSplit => "custom_split",
            AllocationKey::AreaShare => "area_share",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            AllocationKey::Area => "Wohnflaeche",
            AllocationKey::Persons => "Personen",
            AllocationKey::Units => "Gleiche Anteile (pro Einheit)",
            AllocationKey::Consumption => "Verbrauch (Zaehlerstaende)",
            AllocationKey::Days => "Belegungstage",
            AllocationKey::AreaXPersons => "Flaeche x Personen",
            AllocationKey::CustomSplit => "2-Schluessel-Mix (X% A / Rest B)",
            AllocationKey::AreaShare => "Anteil an Bezugsflaeche (frei einstellbar)",
        }
    }
    pub fn short_label(&self) -> &'static str {
        match self {
            AllocationKey::Area => "Flaeche",
            AllocationKey::Persons => "Personen",
            AllocationKey::Units => "Einheiten",
            AllocationKey::Consumption => "Verbrauch",
            AllocationKey::Days => "Tage",
            AllocationKey::AreaXPersons => "Flaeche x Personen",
            AllocationKey::CustomSplit => "Mix",
            AllocationKey::AreaShare => "Anteil Bezugsfl.",
        }
    }
    pub fn hint(&self) -> &'static str {
        match self {
            AllocationKey::Area => "Verteilung nach m2 Wohnflaeche",
            AllocationKey::Persons => "Verteilung nach Personenzahl des Mieters",
            AllocationKey::Units => "Jede Einheit zahlt den gleichen Anteil",
            AllocationKey::Consumption => "Verteilung nach Differenz End- minus Anfangszählerstand (Verbrauch-Tab)",
            AllocationKey::Days => "Verteilung nach belegten Tagen im Abrechnungsjahr",
            AllocationKey::AreaXPersons => "Verteilung nach Flaeche x Personen (typisch fuer Wasser)",
            AllocationKey::CustomSplit => "Zwei Schluessel kombiniert, z.B. 30% Flaeche + 70% Verbrauch (HeizkostenV) oder 60% Flaeche + 40% Personen",
            AllocationKey::AreaShare => "Mieteranteil = Einheit-Flaeche / Bezugsflaeche. Rest (nicht vermietete Flaeche) traegt der Vermieter.",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "area" => AllocationKey::Area,
            "persons" => AllocationKey::Persons,
            "units" => AllocationKey::Units,
            "consumption" => AllocationKey::Consumption,
            "days" => AllocationKey::Days,
            "area_x_persons" => AllocationKey::AreaXPersons,
            "custom_split" | "heating_split" => AllocationKey::CustomSplit,
            "area_share" => AllocationKey::AreaShare,
            _ => AllocationKey::Area,
        }
    }
    pub fn all() -> [AllocationKey; 8] {
        [AllocationKey::Area, AllocationKey::Persons, AllocationKey::Units,
         AllocationKey::Consumption, AllocationKey::Days, AllocationKey::AreaXPersons,
         AllocationKey::CustomSplit, AllocationKey::AreaShare]
    }
    pub fn single_keys() -> [AllocationKey; 6] {
        [AllocationKey::Area, AllocationKey::Persons, AllocationKey::Units,
         AllocationKey::Consumption, AllocationKey::Days, AllocationKey::AreaXPersons]
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Property {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub total_area: f64,
    pub landlord_name: String,
    pub landlord_address: String,
    pub landlord_phone: String,
    pub landlord_email: String,
    pub landlord_iban: String,
    pub landlord_bic: String,
    pub landlord_bank: String,
    pub logo_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Unit {
    pub id: i64,
    pub property_id: i64,
    pub label: String,
    pub area: f64,
    pub rooms: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TenantPeriod {
    pub id: i64,
    pub unit_id: i64,
    pub tenant_name: String,
    pub lease_start: String,
    pub lease_end: Option<String>,
    pub persons: i64,
    pub tenant_address: String,
    pub tenant_number: String,
}

/// Kalendertage des Jahres (Schaltjahr beachten).
pub fn days_in_year(year: i32) -> i32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    if leap { 366 } else { 365 }
}

/// Volle Monate, die eine Mieterperiode in diesem Jahr belegt (fuer die
/// Anzeige "belegt: N Monate").
pub fn months_occupied(t: &TenantPeriod, year: i32) -> i32 {
    let ys = format!("{}-01-01", year);
    let ye = format!("{}-12-31", year);
    let s = t.lease_start.clone().max(ys);
    let e = t.lease_end.clone().unwrap_or_else(|| ye.clone()).min(ye);
    if s > e { return 0; }
    let sm: i32 = s.get(5..7).and_then(|x| x.parse().ok()).unwrap_or(1);
    let em: i32 = e.get(5..7).and_then(|x| x.parse().ok()).unwrap_or(12);
    (em - sm + 1).clamp(0, 12)
}

/// Belegte Kalendertage einer Mieterperiode in diesem Jahr (Mietbeginn und
/// Mietende zaehlen mit). Grundlage der zeitanteiligen Abrechnung.
pub fn days_occupied(t: &TenantPeriod, year: i32) -> i32 {
    let ys = format!("{}-01-01", year);
    let ye = format!("{}-12-31", year);
    let s = t.lease_start.clone().max(ys);
    let e = t.lease_end.clone().unwrap_or_else(|| ye.clone()).min(ye);
    if s > e { return 0; }
    if let (Ok(sd), Ok(ed)) = (
        chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d"),
        chrono::NaiveDate::parse_from_str(&e, "%Y-%m-%d"),
    ) {
        ((ed - sd).num_days() + 1).max(0) as i32
    } else {
        (months_occupied(t, year) * 30).max(0)
    }
}

/// Zeitraum einer Periode innerhalb des Jahres als Text: "01.01.–30.06."
pub fn period_range_label(t: &TenantPeriod, year: i32) -> String {
    let ys = format!("{}-01-01", year);
    let ye = format!("{}-12-31", year);
    let s = t.lease_start.clone().max(ys);
    let e = t.lease_end.clone().unwrap_or_else(|| ye.clone()).min(ye);
    if s > e { return String::new(); }
    let fmt = |iso: &str| -> String {
        if iso.len() >= 10 { format!("{}.{}.", &iso[8..10], &iso[5..7]) } else { iso.to_string() }
    };
    format!("{}–{}", fmt(&s), fmt(&e))
}

/// Zeitanteil (0..1) jeder Periode am Kalenderjahr, nach Tagen.
///
/// Ueberschneiden sich zwei Perioden derselben Einheit (fehlerhafte Eingabe),
/// wird durch die groessere Tagessumme geteilt – so wird nie mehr als ein
/// volles Jahr an Mieter verteilt, der Rest bleibt Vermieteranteil.
pub fn period_fractions(periods: &[TenantPeriod], year: i32) -> Vec<f64> {
    let days: Vec<i32> = periods.iter().map(|p| days_occupied(p, year)).collect();
    let sum: i32 = days.iter().sum();
    let denom = days_in_year(year).max(sum).max(1) as f64;
    days.iter().map(|d| (*d as f64 / denom).clamp(0.0, 1.0)).collect()
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct HouseholdMember {
    pub id: i64,
    pub tenant_period_id: i64,
    pub name: String,
    pub birth_date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CostType {
    pub id: i64,
    pub name: String,
    pub betrkv_number: i32,
    pub allocation_key: AllocationKey,
    pub share_pct: i32,
    pub split_key_a: AllocationKey,
    pub split_key_b: AllocationKey,
    pub reference_area: f64,
    /// Brennstoffkosten im Sinne des CO2KostAufG (Heizung/Warmwasser aus Öl,
    /// Gas, Fernwärme …). Nur diese Kostenarten bekommen den CO₂-Anteil.
    /// Früher wurde das aus dem Verteilerschlüssel geraten – dadurch bekamen
    /// auch „Wasser“ und WP-Strom einen CO₂-Block.
    #[serde(default)]
    pub is_heating: bool,
    /// Betrag steht laut Rechnung je Einheit fest (z. B. Müll pro Wohnung).
    /// Die Beträge liegen in `unit_cost_entry`; `cost_entry` bleibt die Summe.
    #[serde(default)]
    pub direct_invoice: bool,
}

impl CostType {
    pub fn split_description(&self) -> String {
        if self.direct_invoice {
            return "laut Rechnung (Betrag je Einheit)".to_string();
        }
        match self.allocation_key {
            AllocationKey::CustomSplit => format!(
                "{}% {} / {}% {}",
                self.share_pct,
                self.split_key_a.short_label(),
                100 - self.share_pct,
                self.split_key_b.short_label()
            ),
            AllocationKey::AreaShare => {
                if self.reference_area > 0.0 {
                    format!("Anteil an {:.0} m²", self.reference_area)
                } else {
                    "Anteil an Objekt-Gesamtflaeche".to_string()
                }
            }
            k => k.label().to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct MeterReading {
    pub id: i64,
    pub unit_id: i64,
    pub cost_type_id: i64,
    pub year: i32,
    pub meter_number: String,
    pub start_value: f64,
    pub end_value: f64,
}

impl MeterReading {
    pub fn consumption(&self) -> f64 {
        (self.end_value - self.start_value).max(0.0)
    }
}

/// Zusaetzlicher Zaehler im selben Abrechnungsjahr (z. B. nach einem
/// Zaehlerwechsel). Der Verbrauch aller Zaehler einer Einheit wird summiert.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MeterSegment {
    pub id: i64,
    pub unit_id: i64,
    pub cost_type_id: i64,
    pub year: i32,
    /// 1 = erster Zusatzzaehler, 2 = zweiter ... (0 ist der Hauptzaehler)
    pub seq: i64,
    pub meter_number: String,
    pub start_value: f64,
    pub end_value: f64,
}

impl MeterSegment {
    pub fn consumption(&self) -> f64 {
        (self.end_value - self.start_value).max(0.0)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Config {
    pub last_backup: Option<String>,
    pub backup_reminder_days: i64,
    pub last_property_id: Option<i64>,
    pub last_year: Option<i32>,
    pub last_tab: Option<String>,
    /// 2.0: „Nie wieder anzeigen" fuer den Unterstuetzungshinweis im
    /// Abrechnung-Tab. Rein additiv – aeltere Versionen ignorieren den
    /// Schluessel und schreiben ihn auch nicht weg.
    pub support_hint_disabled: bool,
    /// Zuletzt angezeigt am (YYYY-MM-DD) – hoechstens eine Anzeige pro Tag.
    pub support_hint_last_shown: Option<String>,
    /// Bereits gezeigte Abrechnungen als "pid:jahr", kommagetrennt.
    pub support_hint_seen: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            last_backup: None,
            backup_reminder_days: 30,
            last_property_id: None,
            last_year: None,
            last_tab: None,
            support_hint_disabled: false,
            support_hint_last_shown: None,
            support_hint_seen: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum DeleteRequest {
    Property { id: i64, name: String },
    Unit { id: i64, label: String, tenant_count: usize },
    Tenant { id: i64, name: String },
    Household { id: i64, name: String },
    CostType { id: i64, name: String },
    Receipt { id: i64, file_name: String, stored_path: String },
}

/// Betrag im deutschen Format: 1234567 -> "12.345,67 €"
pub fn euro(cents: i64) -> String {
    let neg = cents < 0;
    let c = cents.abs();
    let euro = (c / 100).to_string();
    let mut out = String::new();
    for (i, ch) in euro.chars().enumerate() {
        if i > 0 && (euro.len() - i) % 3 == 0 { out.push('.'); }
        out.push(ch);
    }
    format!("{}{},{:02} €", if neg { "-" } else { "" }, out, c % 100)
}

/// Betrag aus bereits in Euro gerechneten Werten: 1234.5 -> "1.234,50 €"
pub fn euro_f(v: f64) -> String {
    euro((v * 100.0).round() as i64)
}

/// Zahl mit zwei Nachkommastellen und deutschem Komma: 12.345 -> "12,35"
pub fn dec2(v: f64) -> String {
    format!("{:.2}", v).replace('.', ",")
}

/// ISO-Datum (YYYY-MM-DD) → deutsches Format (DD.MM.YYYY)
pub fn iso_to_german(iso: &str) -> String {
    let s = iso.trim();
    if s.is_empty() { return String::new(); }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        d.format("%d.%m.%Y").to_string()
    } else {
        s.to_string()
    }
}

/// Deutsches Datum (DD.MM.YYYY) → ISO (YYYY-MM-DD).
/// Akzeptiert auch D.M.YYYY und ISO direkt.
pub fn german_to_iso(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() { return Ok(String::new()); }
    for fmt in ["%d.%m.%Y", "%d.%m.%y", "%Y-%m-%d"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(s, fmt) {
            return Ok(d.format("%Y-%m-%d").to_string());
        }
    }
    Err(format!("Ungueltiges Datum '{}' (erwartet TT.MM.JJJJ)", s))
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CostEntryData {
    pub cost_type_id: i64,
    pub cost_type_name: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PrepaymentData {
    pub unit_id: i64,
    pub unit_label: String,
    pub amount_cents: i64,
}

/// Ein Beleg (Scan/Foto) zu einer Kostenart – gehoert immer zu Objekt + Jahr.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Receipt {
    pub id: i64,
    pub property_id: i64,
    pub year: i32,
    pub cost_type_id: Option<i64>,
    pub file_name: String,
    pub stored_path: String,
    pub receipt_date: String, // ISO (YYYY-MM-DD), darf leer sein
    pub amount_cents: i64,
    pub added_at: String,
}

/// Vermerk "Abrechnung <Jahr> ist abgeschlossen" (Fristen-Manager).
#[derive(Debug, Clone, Default, Serialize)]
pub struct YearClosure {
    pub id: i64,
    pub property_id: i64,
    pub year: i32,
    pub closed_at: String,
    pub note: String,
}

/// Beleg fuer das Jahres-Archiv (daten.json + ZIP).
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReceiptData {
    pub file_name: String,
    pub cost_type: String,
    pub receipt_date: String,
    pub amount_cents: i64,
    pub added_at: String,
    /// Nur fuer den ZIP-Export – nicht in daten.json schreiben.
    #[serde(skip)]
    pub stored_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct YearArchiveData {
    pub year: i32,
    pub exported_at: String,
    pub property: Property,
    pub units: Vec<Unit>,
    pub tenants: Vec<TenantPeriod>,
    pub households: Vec<HouseholdMember>,
    pub cost_types: Vec<CostType>,
    pub cost_entries: Vec<CostEntryData>,
    pub meter_readings: Vec<MeterReading>,
    pub meter_segments: Vec<MeterSegment>,
    pub prepayments: Vec<PrepaymentData>,
    pub receipts: Vec<ReceiptData>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Co2Data {
    pub id: i64,
    pub property_id: i64,
    pub year: i32,
    pub energy_kwh: f64,          // Brennstoffverbrauch (kWh, brennwertbezogen)
    pub conversion_factor: f64,   // Heizwert/Brennwert (z.B. 0,903 fuer Erdgas)
    pub emission_factor: f64,     // kg CO2/kWh (z.B. 0,20088 fuer Erdgas)
    pub co2_price_eur_per_t: f64, // CO2-Preis in EUR/t (z.B. 45.0)
    pub building_area_m2: f64,    // Gesamtwohnflaeche des Gebaeudes
    pub is_nonresidential: bool,  // Nichtwohngebaeude -> 50/50
    pub is_monument: bool,        // Altbestand: keine Denkmal-Sonderregel mehr (wird nicht mehr ausgewertet)
}

#[derive(Debug, Clone, Serialize)]
pub struct Co2Result {
    pub specific_co2: f64,        // kg CO2/m2/a
    pub stufe: u8,                // 1-10
    pub tenant_pct: f64,          // Mieteranteil in %
    pub landlord_pct: f64,        // Vermieteranteil in %
    pub total_co2_kg: f64,
    pub total_cost_eur: f64,
    pub landlord_share_eur: f64,
    pub tenant_share_eur: f64,
}

/// Unveraenderliches Abbild einer erstellten Abrechnung (Nachweis).
/// Wird bei jedem PDF-/ZIP-Export geschrieben und kann spaeter exakt
/// so wieder angezeigt oder erneut als PDF erzeugt werden.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BillingSnapshot {
    pub id: i64,
    pub property_id: i64,
    pub year: i32,
    pub created_at: String,
    /// "single" (ein Mieter), "all" (alle Mieter) oder "zip" (Jahresarchiv)
    pub kind: String,
    pub unit_id: Option<i64>,
    pub format_version: i64,
    /// SHA-256 ueber payload_json (Manipulationsnachweis)
    pub hash: String,
    pub payload_json: String,
    pub note: String,
}

/// Inhalt des Snapshots (als JSON gespeichert).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SnapshotPayload {
    pub format_version: i64,
    pub created_at: String,
    pub created_with: String,
    pub year: i32,
    pub property: Property,
    pub statements: Vec<crate::calc::Statement>,
    pub total_costs_cents: i64,
    /// Summe aller Mieteranteile (Kontrolle gegen total_costs_cents)
    pub total_share_cents: i64,
}

impl BillingSnapshot {
    /// Kurzform des Hashes fuer die Tabelle (erste 12 Zeichen).
    pub fn short_hash(&self) -> String {
        self.hash.chars().take(12).collect()
    }
    pub fn kind_label(&self) -> &'static str {
        match self.kind.as_str() {
            "single" => "Einzel-PDF",
            "all" => "Alle Mieter",
            "zip" => "Jahresarchiv (ZIP)",
            _ => "Export",
        }
    }
}

/// Eintrag im "Verlauf" (Audit-Log): wer/wann welcher Wert geaendert wurde.
#[derive(Debug, Clone, Default, Serialize)]
pub struct AuditEntry {
    pub id: i64,
    pub at: String,
    pub property_id: Option<i64>,
    pub entity: String,
    pub entity_id: Option<i64>,
    pub action: String,
    pub detail: String,
}

impl AuditEntry {
    pub fn action_label(&self) -> &'static str {
        match self.action.as_str() {
            "create" => "neu",
            "update" => "geändert",
            "delete" => "gelöscht",
            "close_year" => "Jahr abgeschlossen",
            "reopen_year" => "Jahr wieder geöffnet",
            "copy_year" => "Jahr übernommen",
            _ => "Änderung",
        }
    }
}
