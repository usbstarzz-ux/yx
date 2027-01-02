use super::block::{Action, Field, Row};
use super::picture::Kind;
use super::user::shown_name;
use super::*;
use crate::words::say;

pub fn page(page: &Where, service: &Service, _: &str) -> Answer {
    let Where::Login = page else {
        return Ok(Found::default());
    };
    if service.signed_in() {
        let mut blocks = vec![Block::Title(say!("Account"), None)];
        if let Ok(id) = service.me() {
            if let Ok(user) = service.get_once("users", &format!("/v1/users/{id}")) {
                blocks.push(Block::Row(Row {
                    picture: Some((Kind::Head, id)),
                    round: true,
                    title: shown_name(&user),
                    about: format!("@{}", user.get("name").text()),
                    open: Some(Action::Go(Where::Profile(id))),
                    buttons: vec![],
                }));
            }
            blocks.push(Block::Choices(vec![
                (say!("Profile"), Action::Go(Where::Profile(id)), false),
                (say!("Sign out"), Action::SignOut, false),
            ]));
            blocks.push(Block::Note(say!("You are signed in.")));
            return Ok(blocks.into());
        }
        blocks.push(Block::Choices(vec![(
            say!("Sign out"),
            Action::SignOut,
            false,
        )]));
        return Ok(blocks.into());
    }
    let blocks = vec![
        Block::Title(say!("Sign in"), None),
        Block::Field(Field {
            slot: 0,
            label: say!("Username"),
            hint: say!("Username"),
            text: String::new(),
            secret: false,
        }),
        Block::Field(Field {
            slot: 1,
            label: say!("Password"),
            hint: say!("Password"),
            text: String::new(),
            secret: true,
        }),
        Block::Choices(vec![
            (say!("Sign in"), Action::SignIn, true),
            (
                say!("Create account"),
                Action::Browser("https://www.roblox.com/CreateAccount".into()),
                false,
            ),
        ]),
        Block::Note(say!(
            "Use your Roblox account. yx keeps you signed in for Roblox and its games."
        )),
    ];
    Ok(blocks.into())
}
