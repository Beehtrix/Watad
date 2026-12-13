use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};
use watad_checker::morphology::Action;
use watad_daira::CircleId;
use watad_lugha::{catalog, meter::MeterProfile, program::Change};

type GroupKey = (usize, u16, u16, bool, bool, String);

fn half(profile: &MeterProfile, form: usize, sadr: bool) -> Value {
    let definition = profile.definition();
    let recipes = if sadr {
        &definition.forms[form].sadr
    } else {
        &definition.forms[form].ajuz
    };
    let kernel = &profile.kernel().forms[form];
    let slots = if sadr { &kernel.sadr } else { &kernel.ajuz };
    let source = &profile.structured().forms[form];
    let programs = if sadr { &source.sadr } else { &source.ajuz };
    json!(recipes.iter().zip(slots).enumerate().map(|(i, (choices, slot))| {
        assert_eq!(choices.len(), slot.words.len());
        json!({
            "base": definition.meter.feet()[i].name_ar(),
            "choices": choices.iter().zip(&slot.words).enumerate().map(|(j, (recipe, word))| json!({
                "letters": programs[i].programs[j].actions.len(),
                "deleted": programs[i].programs[j].actions.iter().enumerate()
                    .filter_map(|(k,a)| (*a == Action::Delete).then_some(k+1)).collect::<Vec<_>>(),
                "operations": recipe.iter().map(|change| json!({
                    "name": change.name_ar(),
                    "kind": match change {
                        Change::Unchanged => "سالم",
                        Change::Zihaf(_) => "زحاف",
                        Change::Illa(_) => "علة",
                        Change::NonbindingIlla(_) | Change::Tashith => "علة غير لازمة",
                    },
                })).collect::<Vec<_>>(),
                "recipe": format!("{recipe:?}"),
                "word": word.iter().map(|b| if *b == 1 { '/' } else { '0' }).collect::<String>(),
            })).collect::<Vec<_>>()
        })
    }).collect::<Vec<_>>())
}

fn intern(value: Value, pool: &mut Vec<Value>, ids: &mut HashMap<String, usize>) -> usize {
    let key = value.to_string();
    if let Some(id) = ids.get(&key) {
        return *id;
    }
    let id = pool.len();
    pool.push(value);
    ids.insert(key, id);
    id
}

pub fn catalog() -> Result<String, watad_lugha::meter::Error> {
    let mut meters = Vec::new();
    for meter in catalog::meters() {
        let mut item = json!({
            "id": meter.id(), "name": meter.name_ar(), "circle": meter.circle().id(),
            "feet": meter.feet().iter().map(|f| f.name_ar()).collect::<Vec<_>>(),
            "rotation": meter.rotation(), "used": false,
        });
        if let Some(profile) = catalog::hashimi(meter)? {
            let d = profile.definition();
            let mut halves = Vec::new();
            let mut ids = HashMap::new();
            let mut groups: BTreeMap<GroupKey, Value> = BTreeMap::new();
            for (i, f) in d.forms.iter().enumerate() {
                let s = intern(half(&profile, i, true), &mut halves, &mut ids);
                let a = intern(half(&profile, i, false), &mut halves, &mut ids);
                let rules = json!(
                    f.constraints
                        .iter()
                        .map(|r| json!({
                            "left": r.left, "leftLetter": r.left_letter + 1,
                            "right": r.right, "rightLetter": r.right_letter + 1,
                        }))
                        .collect::<Vec<_>>()
                );
                let group = groups
                    .entry((
                        f.feet,
                        f.context,
                        f.class.0,
                        f.initial_only,
                        f.ajuz.is_empty(),
                        rules.to_string(),
                    ))
                    .or_insert_with(|| {
                        json!({
                            "feet": f.feet, "context": f.context, "class": f.class.0,
                            "initial": f.initial_only, "single": f.ajuz.is_empty(), "rows": [],
                        "rules": rules
                        })
                    });
                group["rows"].as_array_mut().unwrap().push(json!([i, s, a]));
            }
            item["used"] = json!(true);
            item["profile"] = json!([d.id.family, d.id.revision]);
            item["source"] = json!(d.source);
            item["count"] = json!(d.forms.len());
            item["halves"] = json!(halves);
            item["groups"] = json!(groups.into_values().collect::<Vec<_>>());
            item["requirements"] = json!(d.requirements);
        }
        meters.push(item);
    }
    Ok(json!({
        "schema": 1,
        "circles": (0..5).map(|id| {
            let c = CircleId::from_id(id);
            json!({"id": id, "name": c.name_ar()})
        }).collect::<Vec<_>>(),
        "meters": meters,
    })
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn graph_preserves_every_source_row_and_compiled_word() {
        let graph: Value = serde_json::from_str(&catalog().unwrap()).unwrap();
        assert_eq!(graph["circles"].as_array().unwrap().len(), 5);
        assert_eq!(graph["meters"].as_array().unwrap().len(), 22);
        for (item, meter) in graph["meters"]
            .as_array()
            .unwrap()
            .iter()
            .zip(catalog::meters())
        {
            let Some(profile) = catalog::hashimi(meter).unwrap() else {
                assert_eq!(item["used"], false);
                assert!(item.get("groups").is_none());
                continue;
            };
            let d = profile.definition();
            let mut seen = vec![false; d.forms.len()];
            assert_eq!(item["requirements"], json!(d.requirements));
            for group in item["groups"].as_array().unwrap() {
                for row in group["rows"].as_array().unwrap() {
                    let index = row[0].as_u64().unwrap() as usize;
                    assert!(!seen[index], "source row appears twice");
                    seen[index] = true;
                    let f = &d.forms[index];
                    assert_eq!(group["class"], f.class.0);
                    assert_eq!(group["context"], f.context);
                    assert_eq!(group["initial"], f.initial_only);
                    assert_eq!(group["feet"], f.feet);
                    assert_eq!(group["single"], f.ajuz.is_empty());
                    for (column, expected) in [
                        (1, &profile.kernel().forms[index].sadr),
                        (2, &profile.kernel().forms[index].ajuz),
                    ] {
                        let half = &item["halves"][row[column].as_u64().unwrap() as usize];
                        assert_eq!(half.as_array().unwrap().len(), expected.len());
                        for (slot, expected_slot) in half.as_array().unwrap().iter().zip(expected) {
                            let choices = slot["choices"].as_array().unwrap();
                            assert_eq!(choices.len(), expected_slot.words.len());
                            for (choice, word) in choices.iter().zip(&expected_slot.words) {
                                let decoded: Vec<_> = choice["word"]
                                    .as_str()
                                    .unwrap()
                                    .bytes()
                                    .map(|b| match b {
                                        b'/' => 1,
                                        b'0' => 0,
                                        _ => panic!("non-beat in graph"),
                                    })
                                    .collect();
                                assert_eq!(decoded, *word);
                            }
                        }
                    }
                }
            }
            assert!(seen.iter().all(|seen| *seen), "graph omitted a source row");
        }
    }

    #[test]
    fn graph_exposes_rule_flags_and_forbidden_edges() {
        let graph: Value = serde_json::from_str(&catalog().unwrap()).unwrap();
        let m = graph["meters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == watad_daira::MeterName::Mujtathth.id())
            .unwrap();
        for meter in graph["meters"].as_array().unwrap() {
            let Some(groups) = meter["groups"].as_array() else {
                continue;
            };
            for group in groups {
                for rule in group["rules"].as_array().unwrap() {
                    let left = rule["left"].as_u64().unwrap();
                    let right = rule["right"].as_u64().unwrap();
                    assert_eq!(right, left + 1, "renderer assumes adjacent rules");
                }
            }
        }
        let mut saw_rule = false;
        let mut saw_forbidden = false;
        for group in m["groups"].as_array().unwrap() {
            let rules = group["rules"].as_array().unwrap();
            if rules.is_empty() {
                continue;
            }
            saw_rule = true;
            for row in group["rows"].as_array().unwrap() {
                for column in [1, 2] {
                    let half = m["halves"][row[column].as_u64().unwrap() as usize]
                        .as_array()
                        .unwrap();
                    for rule in rules {
                        let left = rule["left"].as_u64().unwrap() as usize;
                        let right = rule["right"].as_u64().unwrap() as usize;
                        let Some(left_slot) = half.get(left) else {
                            continue;
                        };
                        let Some(right_slot) = half.get(right) else {
                            continue;
                        };
                        for left_choice in left_slot["choices"].as_array().unwrap() {
                            let left_deleted = left_choice["deleted"].as_array().unwrap();
                            let left_forbidden = left_deleted
                                .iter()
                                .any(|x| x.as_u64() == rule["leftLetter"].as_u64());
                            if !left_forbidden {
                                continue;
                            }
                            for right_choice in right_slot["choices"].as_array().unwrap() {
                                let right_deleted = right_choice["deleted"].as_array().unwrap();
                                if right_deleted
                                    .iter()
                                    .any(|x| x.as_u64() == rule["rightLetter"].as_u64())
                                {
                                    saw_forbidden = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(saw_rule);
        assert!(saw_forbidden, "the graph must contain a rule-filtered edge");
    }

    #[test]
    fn wafir_exact_duplicates_are_removed_without_losing_semantics_or_witnesses() {
        let graph: Value = serde_json::from_str(&catalog().unwrap()).unwrap();
        let meters = graph["meters"].as_array().unwrap();
        let total: u64 = meters
            .iter()
            .map(|m| m["count"].as_u64().unwrap_or(0))
            .sum();
        assert_eq!(total, 147);
        let m = meters
            .iter()
            .find(|m| m["id"] == watad_daira::MeterName::Wafir.id())
            .unwrap();
        assert_eq!(m["count"], 8);
        assert_eq!(m["profile"], json!([2005, 2]));
        assert_eq!(m["requirements"], json!([[0, 1, 2, 5, 6]]));

        let mut semantics = BTreeSet::new();
        let mut row_semantics = BTreeMap::new();
        for group in m["groups"].as_array().unwrap() {
            let class = group["class"].as_u64().unwrap();
            let context = group["context"].as_u64().unwrap();
            let initial = group["initial"].as_bool().unwrap();
            let feet = group["feet"].as_u64().unwrap();
            for row in group["rows"].as_array().unwrap() {
                let sadr = row[1].as_u64().unwrap();
                let ajuz = row[2].as_u64().unwrap();
                assert!(
                    semantics.insert((class, context, initial, feet, sadr, ajuz)),
                    "duplicate Wafir semantic row"
                );
                row_semantics.insert(row[0].as_u64().unwrap(), (class, context));
            }
        }
        assert_eq!(semantics.len(), 8);

        for class in [1, 2] {
            let group = m["groups"]
                .as_array()
                .unwrap()
                .iter()
                .find(|g| g["class"] == class && g["context"] == 1 && g["initial"] == true)
                .unwrap();
            assert_eq!(group["rows"].as_array().unwrap().len(), 1);
        }

        let required: BTreeSet<_> = m["requirements"][0]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| row_semantics[&i.as_u64().unwrap()])
            .collect();
        assert_eq!(required.len(), 5);
        assert!(required.contains(&(0, 0)));
        assert!(required.contains(&(1, 0)));
        assert!(required.contains(&(2, 0)));
        assert!(required.contains(&(0, 1)));
        assert!(required.contains(&(1, 1)));
    }
}
