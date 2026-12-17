use super::*;

fn call(name: &str, args: Value) -> Result<Action, Rejection> {
    parse_action(name, &args)
}

#[test]
fn tool_schema_lists_every_parser_tool() {
    let tools = tools();
    let names: Vec<_> = tools[0]["functionDeclarations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        names,
        ["click", "type_text", "press_key", "scroll", "open_app"]
    );
    for declaration in tools[0]["functionDeclarations"].as_array().unwrap() {
        assert_eq!(declaration["behavior"], "BLOCKING");
    }
    for name in &names {
        assert_ne!(call(name, json!({})), Err(Rejection::UnknownTool));
    }
}

#[test]
fn click_validation() {
    assert_eq!(
        call("click", json!({"x": 500, "y": 250.4})),
        Ok(Action::Click {
            x: 500,
            y: 250,
            button: Button::Left,
            double: false
        })
    );
    assert_eq!(
        call(
            "click",
            json!({"x": 1, "y": 2, "button": "right", "double": true})
        ),
        Ok(Action::Click {
            x: 1,
            y: 2,
            button: Button::Right,
            double: true
        })
    );
    for bad in [
        json!({"x": 1001, "y": 0}),
        json!({"x": -1, "y": 0}),
        json!({"x": "5", "y": 0}),
        json!({"y": 0}),
        json!({"x": 1, "y": 1, "button": "middle"}),
    ] {
        assert_eq!(call("click", bad), Err(Rejection::BadArguments));
    }
}

#[test]
fn text_and_keys() {
    assert_eq!(
        call("type_text", json!({"text": "Merhaba dünya"})),
        Ok(Action::TypeText("Merhaba dünya".into()))
    );
    assert!(call("type_text", json!({"text": ""})).is_err());
    assert!(call("type_text", json!({"text": "a\u{1b}b"})).is_err());
    assert!(call("type_text", json!({"text": "x".repeat(MAX_TEXT + 1)})).is_err());
    assert_eq!(
        call("press_key", json!({"key": "L", "modifiers": ["command"]})),
        Ok(Action::PressKey(
            Key::Char('l'),
            Modifiers {
                command: true,
                ..Default::default()
            }
        ))
    );
    assert_eq!(
        call("press_key", json!({"key": "Enter"})),
        Ok(Action::PressKey(Key::Return, Modifiers::default()))
    );
    assert!(call("press_key", json!({"key": "F13"})).is_err());
    assert!(call("press_key", json!({"key": "ş"})).is_err());
    assert!(call("press_key", json!({"key": "a", "modifiers": ["hyper"]})).is_err());
}

#[test]
fn keycodes_are_unique() {
    let mut seen = std::collections::HashMap::new();
    for c in (b'a'..=b'z')
        .chain(b'0'..=b'9')
        .map(char::from)
        .chain("=-][';\\,/.`".chars())
    {
        let code = Key::Char(c).mac_keycode().unwrap_or_else(|| panic!("{c}"));
        if let Some(prev) = seen.insert(code, c) {
            panic!("{c} and {prev} share keycode {code}");
        }
    }
    assert_eq!(Key::Char('a').mac_keycode(), Some(0));
    assert_eq!(Key::Char('l').mac_keycode(), Some(37));
    assert_eq!(Key::Char('n').mac_keycode(), Some(45));
    assert_eq!(Key::Return.mac_keycode(), Some(36));
}

#[test]
fn scroll_and_open_app() {
    assert_eq!(
        call("scroll", json!({"x": 10, "y": 20, "amount": -5})),
        Ok(Action::Scroll {
            x: 10,
            y: 20,
            amount: -5
        })
    );
    assert!(call("scroll", json!({"x": 10, "y": 20, "amount": 0})).is_err());
    assert!(call("scroll", json!({"x": 10, "y": 20, "amount": 99})).is_err());
    assert_eq!(
        call("open_app", json!({"name": "Safari.app"})),
        Ok(Action::OpenApp("Safari".into()))
    );
    for bad in [
        "",
        "-a Terminal",
        "../../bin/sh",
        "a;rm",
        "/Applications/Foo",
    ] {
        assert!(call("open_app", json!({ "name": bad })).is_err(), "{bad}");
    }
}

#[test]
fn parses_live_tool_call() {
    let msg = json!({"toolCall": {"functionCalls": [
        {"id": "c1", "name": "click", "args": {"x": 100, "y": 900}},
        {"id": "c2", "name": "rm_rf", "args": {}}
    ]}});
    let calls = parse_tool_call(&msg).unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].id, "c1");
    assert!(calls[0].action.is_ok());
    assert_eq!(calls[1].action, Err(Rejection::UnknownTool));
    assert!(parse_tool_call(&json!({"serverContent": {}})).is_none());
    assert_eq!(
        cancelled_ids(&json!({"toolCallCancellation": {"ids": ["c1"]}})),
        ["c1"]
    );
}

#[test]
fn response_shape() {
    let ok = response("c1", "click", &Outcome::Done);
    let r = &ok["toolResponse"]["functionResponses"][0];
    assert_eq!(r["id"], "c1");
    assert_eq!(r["name"], "click");
    assert!(r["response"]["result"].is_string());
    let no = response("c2", "click", &Outcome::Rejected("user rejected"));
    assert!(
        no["toolResponse"]["functionResponses"][0]["response"]["error"]
            .as_str()
            .unwrap()
            .contains("user rejected")
    );
}

#[test]
fn coordinates_map_to_points() {
    let screen = Screen {
        origin_x: 0.0,
        origin_y: 0.0,
        width: 1512.0,
        height: 982.0,
    };
    assert_eq!(screen.to_points(500, 500), (756.0, 491.0));
    assert_eq!(screen.to_points(0, 0), (1.0, 1.0));
    assert_eq!(screen.to_points(1000, 1000), (1511.0, 981.0));
}

#[test]
fn sensitive_actions_always_confirm() {
    let cmd = Modifiers {
        command: true,
        ..Default::default()
    };
    assert!(always_confirm(&Action::PressKey(Key::Char('q'), cmd)));
    assert!(!always_confirm(&Action::PressKey(Key::Char('l'), cmd)));
    assert!(always_confirm(&Action::OpenApp("Terminal".into())));
    assert!(!always_confirm(&Action::OpenApp("Safari".into())));
    assert!(always_confirm(&Action::TypeText("a\nb".into())));
}

#[test]
fn approvals_expire_and_follow_stop() {
    let call = Call {
        id: "c".into(),
        name: "click".into(),
        action: Ok(Action::TypeText("x".into())),
    };
    let p = Pending::new(call, 3);
    let now = Instant::now();
    assert!(p.redeemable(3, now));
    assert!(!p.redeemable(4, now));
    assert!(!p.redeemable(3, p.created + APPROVAL_TTL));
}

#[test]
fn descriptions() {
    let a = Action::PressKey(
        Key::Char('l'),
        Modifiers {
            command: true,
            ..Default::default()
        },
    );
    assert_eq!(describe(&a, true), "Tuş: ⌘L");
    assert_eq!(
        describe(&Action::TypeText("selam".into()), true),
        "Yaz: “selam”"
    );
    assert!(describe(&Action::OpenApp("Safari".into()), false).contains("Safari"));
}
