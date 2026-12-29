//! Достижения игр Steam из файлов, которые клиент хранит на этом компьютере: вход и интернет не нужны
use crate::games::steam_root;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs};
use winreg::{enums::*, RegKey};

#[derive(Debug, Clone, PartialEq)]
pub enum Kv { Dir(BTreeMap<String, Kv>), Str(String), Num(i64) }
impl Kv {
    fn get(&self, k: &str) -> Option<&Kv> { if let Kv::Dir(m) = self { m.iter().find(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1) } else { None } }
    fn text(&self, k: &str) -> &str { if let Some(Kv::Str(s)) = self.get(k) { s } else { "" } }
    fn num(&self, k: &str) -> i64 { match self.get(k) { Some(Kv::Num(n)) => *n, Some(Kv::Str(s)) => s.parse().unwrap_or(0), _ => 0 } }
    fn dir(&self) -> impl Iterator<Item = (&String, &Kv)> { if let Kv::Dir(m) = self { Some(m.iter()) } else { None }.into_iter().flatten() }
}

/// Двоичный KeyValues от Valve
pub fn parse(b: &[u8]) -> Option<Kv> {
    fn text(b: &[u8], i: &mut usize) -> Option<String> { let n = b.get(*i..)?.iter().position(|c| *c == 0)?; let s = String::from_utf8_lossy(&b[*i..*i + n]).into_owned(); *i += n + 1; Some(s) }
    fn take<const N: usize>(b: &[u8], i: &mut usize) -> Option<[u8; N]> { let v = b.get(*i..*i + N)?.try_into().ok()?; *i += N; Some(v) }
    fn dir(b: &[u8], i: &mut usize, deep: u8) -> Option<Kv> {
        if deep > 32 { return None }
        let mut m = BTreeMap::new();
        loop {
            let t = match b.get(*i) { None if deep == 0 => break, x => *x? };
            *i += 1;
            if t == 8 { break }
            let k = text(b, i)?;
            m.insert(k, match t {
                0 => dir(b, i, deep + 1)?,
                1 => Kv::Str(text(b, i)?),
                2 | 4 | 6 => Kv::Num(i32::from_le_bytes(take(b, i)?) as i64),
                3 => Kv::Num(f32::from_le_bytes(take(b, i)?) as i64),
                7 | 10 => Kv::Num(i64::from_le_bytes(take(b, i)?)),
                _ => return None,
            });
        }
        Some(Kv::Dir(m))
    }
    dir(b, &mut 0, 0)
}

pub fn combine(app: &str, schema: &Kv, user: Option<&Kv>) -> Value {
    let root = schema.get(app).or_else(|| schema.dir().next().map(|x| x.1)).cloned().unwrap_or(Kv::Num(0));
    let cache = user.and_then(|u| u.get("cache").or_else(|| u.dir().next().map(|x| x.1)));
    let mut list = vec![];
    for (id, st) in root.get("stats").into_iter().flat_map(|s| s.dir()) {
        let Some(bits) = st.get("bits") else { continue };
        let mine = cache.and_then(|c| c.get(id));
        let data = mine.map(|m| m.num("data")).unwrap_or(0);
        for (n, a) in bits.dir() {
            let bit = n.parse::<u32>().unwrap_or(0).min(31);
            let got = data as u32 >> bit & 1 == 1;
            let Some(d) = a.get("display") else { continue };
            let lang = |k: &str| match d.get(k) { Some(Kv::Str(s)) => s.clone(), Some(x) => ["russian", "english"].iter().map(|l| x.text(l)).find(|s| !s.is_empty()).unwrap_or("").into(), None => String::new() };
            let (hidden, name, icon) = (d.num("hidden") != 0, lang("name"), d.text(if got { "icon" } else { "icon_gray" }));
            list.push(json!({ "id": a.text("name"), "name": if name.is_empty() { a.text("name").to_string() } else { name }, "desc": if hidden && !got { "Скрытое достижение".into() } else { lang("desc") }, "got": got,
                "at": mine.and_then(|m| m.get("AchievementTimes")).map(|t| t.num(n)).filter(|_| got), "icon": if icon.is_empty() { None } else { Some(format!("https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/{app}/{icon}")) } }));
        }
    }
    // свежие сверху, затем закрытые
    list.sort_by_key(|a| (a["got"] != true, std::cmp::Reverse(a["at"].as_i64())));
    json!({ "list": list, "got": list.iter().filter(|a| a["got"] == true).count() })
}

pub fn achievements(app: &str) -> Value {
    if !app.chars().all(|c| c.is_ascii_digit()) { return Value::Null }
    let Some(dir) = steam_root().map(|r| r.join("appcache").join("stats")) else { return Value::Null };
    let Some(schema) = fs::read(dir.join(format!("UserGameStatsSchema_{app}.bin"))).ok().and_then(|b| parse(&b)) else { return Value::Null };
    let me: u32 = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess").and_then(|k| k.get_value("ActiveUser")).unwrap_or(0);
    // Steam закрыт: берём последний изменённый файл этой игры
    let file = Some(dir.join(format!("UserGameStats_{me}_{app}.bin"))).filter(|f| f.is_file()).or_else(|| fs::read_dir(&dir).ok()?.flatten().filter(|f| { let n = f.file_name().to_string_lossy().into_owned(); n.starts_with("UserGameStats_") && n.ends_with(&format!("_{app}.bin")) }).max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok()).map(|f| f.path()));
    combine(app, &schema, file.and_then(|f| fs::read(f).ok()).and_then(|b| parse(&b)).as_ref())
}

/// Достижения Steam, полученные за год: сколько, в каких играх и какие последние
pub fn year(from: i64, to: i64) -> Value {
    let Some(dir) = steam_root().map(|r| r.join("appcache").join("stats")) else { return json!({ "n": 0, "games": [], "last": [] }) };
    let apps: std::collections::BTreeSet<String> = fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|f| Some(f.file_name().to_string_lossy().strip_prefix("UserGameStatsSchema_")?.strip_suffix(".bin")?.to_string())).collect();
    let (mut games, mut all) = (vec![], vec![]);
    for a in apps {
        let r = achievements(&a);
        let got: Vec<&Value> = r["list"].as_array().into_iter().flatten().filter(|x| x["got"] == true && x["at"].as_i64().is_some_and(|t| t >= from && t < to)).collect();
        if got.is_empty() { continue }
        games.push(json!({ "id": format!("steam:{a}"), "n": got.len() }));
        all.extend(got.into_iter().map(|x| { let mut x = x.clone(); x["app"] = format!("steam:{a}").into(); x }));
    }
    games.sort_by_key(|g| std::cmp::Reverse(g["n"].as_u64())); all.sort_by_key(|x| std::cmp::Reverse(x["at"].as_i64()));
    let n = all.len(); all.truncate(12);
    json!({ "n": n, "games": games, "last": all })
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn dump(k: &Kv) -> Vec<u8> {
        let mut o = vec![];
        for (n, v) in k.dir() { let (t, body) = match v { Kv::Dir(_) => (0, dump(v)), Kv::Str(s) => (1, [s.as_bytes(), &[0]].concat()), Kv::Num(x) => (2, (*x as i32).to_le_bytes().to_vec()) }; o.push(t); o.extend(n.as_bytes()); o.push(0); o.extend(body) }
        o.push(8); o
    }
    fn d(v: Vec<(&str, Kv)>) -> Kv { Kv::Dir(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
    fn s(x: &str) -> Kv { Kv::Str(x.into()) }
    #[test] fn reads_unlocked() {
        let ach = |n: &str, ru: &str, hidden: &str| d(vec![("name", s(n)), ("display", d(vec![("name", d(vec![("english", s("En")), ("russian", s(ru))])), ("desc", d(vec![("english", s("Do it"))])), ("hidden", s(hidden)), ("icon", s("a.jpg")), ("icon_gray", s("b.jpg"))]))]);
        let schema = d(vec![("77", d(vec![("stats", d(vec![("1", d(vec![("type", s("4")), ("bits", d(vec![("0", ach("A", "Первый", "0")), ("5", ach("B", "", "1"))]))])), ("2", d(vec![("type", s("1"))]))]))]))]);
        let user = d(vec![("cache", d(vec![("crc", Kv::Num(-5)), ("1", d(vec![("data", Kv::Num(1)), ("AchievementTimes", d(vec![("0", Kv::Num(1700000000))]))]))]))]);
        let (a, b) = (parse(&dump(&schema)).unwrap(), parse(&dump(&user)).unwrap());
        assert_eq!((&a, &b), (&schema, &user));
        let r = combine("77", &a, Some(&b));
        assert_eq!((r["got"].as_u64(), r["list"].as_array().unwrap().len()), (Some(1), 2));
        assert_eq!((&r["list"][0]["name"], &r["list"][0]["at"]), (&json!("Первый"), &json!(1700000000)));
        assert_eq!((&r["list"][1]["name"], &r["list"][1]["desc"]), (&json!("En"), &json!("Скрытое достижение")));
        assert!(parse(&[1, 65]).is_none());
    }
}
