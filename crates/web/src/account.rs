//! Sign-in and sign-up forms, and the account area of the header.

use dioxus::prelude::*;
use distributor_shared::Capability;
use distributor_shared::dto::{LoginRequest, RegisterRequest, SessionView, UpdateDetailsRequest};
use distributor_shared::order::OrderFilter;
use distributor_shared::validation::{ADDRESS_MAX, NAME_MAX, PASSWORD_MAX, PASSWORD_MIN, PHONE_MAX, PHONE_PATTERN, USERNAME_MAX, USERNAME_MIN};

use crate::cart::CartLink;
use crate::session::{use_session, SessionState};
use crate::{api, Route};

/// Link to the sign-in form that brings the visitor back to this page after.
#[component]
pub fn SignInLink(children: Element) -> Element {
    let session = use_session();
    let here = use_route::<Route>();
    rsx! {
        Link { to: Route::SignIn {}, onclick: move |_| session.remember_page(here.clone()), {children} }
    }
}

#[component]
pub fn AccountMenu() -> Element {
    let session = use_session();
    let here = use_route::<Route>();
    let mut failed = use_signal(|| false);

    let sign_out = move |_| async move {
        let result = api::sign_out().await;
        failed.set(result.is_err());
        if result.is_ok() {
            session.signed_out();
        }
    };

    rsx! {
        nav { class: "account", "aria-label": "Account",
            match session.state() {
                SessionState::Unknown => rsx! {},
                SessionState::Guest => rsx! {
                    SignInLink { "Sign in" }
                    Link { to: Route::SignUp {}, onclick: move |_| session.remember_page(here.clone()), "Create account" }
                },
                SessionState::SignedIn(user) => rsx! {
                    CartLink {}
                    if session.can(Capability::ViewOrderHistory) {
                        Link { to: Route::OrdersPage {}, "Orders" }
                    }
                    if session.can(Capability::ManageOrders) {
                        Link { to: Route::AdminOrders { show: OrderFilter::Open, page: 1 }, "Customer orders" }
                    }
                    Link { to: Route::AccountPage {}, class: "account-name", "{user.first_name} {user.last_name}" }
                    if failed() {
                        span { role: "alert", "Could not sign out. Try again." }
                    }
                    button { r#type: "button", onclick: sign_out, "Sign out" }
                },
            }
        }
    }
}

#[component]
pub fn SignIn() -> Element {
    let session = use_session();
    let username = use_signal(String::new);
    let password = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut sending = use_signal(|| false);

    let submit = move |event: FormEvent| async move {
        event.prevent_default();
        if sending() {
            return;
        }
        sending.set(true);
        error.set(None);
        let body = LoginRequest { username: username(), password: password() };
        match api::sign_in(&body).await {
            Ok(user) => session.signed_in(user),
            Err(message) => {
                error.set(Some(message));
                sending.set(false);
            }
        }
    };

    rsx! {
        document::Title { "Sign in | 5H's Distributor" }
        FormPage { heading: "Sign in",
            form { onsubmit: submit,
                FormError { message: error() }
                Field { id: "username", label: "Username", value: username, autocomplete: "username", required: true }
                PasswordField { value: password, autocomplete: "current-password" }
                button { r#type: "submit", class: "primary", aria_disabled: sending(),
                    if sending() { "Signing in" } else { "Sign in" }
                }
            }
            p { "New here? " Link { to: Route::SignUp {}, "Create an account" } }
        }
    }
}

#[component]
pub fn SignUp() -> Element {
    let session = use_session();
    let first_name = use_signal(String::new);
    let last_name = use_signal(String::new);
    let username = use_signal(String::new);
    let password = use_signal(String::new);
    let address = use_signal(String::new);
    let phone = use_signal(String::new);
    let birthday = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut sending = use_signal(|| false);

    let submit = move |event: FormEvent| async move {
        event.prevent_default();
        if sending() {
            return;
        }
        sending.set(true);
        error.set(None);
        let optional = |value: String| Some(value).filter(|v| !v.trim().is_empty());
        let body = RegisterRequest {
            username: username(),
            password: password(),
            first_name: first_name(),
            last_name: last_name(),
            address: optional(address()),
            phone: optional(phone()),
            birthday: optional(birthday()),
        };
        match api::sign_up(&body).await {
            Ok(user) => session.signed_in(user),
            Err(message) => {
                error.set(Some(message));
                sending.set(false);
            }
        }
    };

    rsx! {
        document::Title { "Create account | 5H's Distributor" }
        FormPage { heading: "Create account",
            form { onsubmit: submit,
                FormError { message: error() }
                div { class: "field-pair",
                    Field { id: "first-name", label: "First name", value: first_name, autocomplete: "given-name", required: true, maxlength: NAME_MAX }
                    Field { id: "last-name", label: "Last name", value: last_name, autocomplete: "family-name", required: true, maxlength: NAME_MAX }
                }
                Field {
                    id: "username",
                    label: "Username",
                    value: username,
                    autocomplete: "username",
                    required: true,
                    minlength: USERNAME_MIN,
                    maxlength: USERNAME_MAX,
                    pattern: "[A-Za-z0-9._\\-]+",
                    hint: "{USERNAME_MIN} to {USERNAME_MAX} letters, digits, dots, dashes or underscores.",
                }
                PasswordField {
                    value: password,
                    autocomplete: "new-password",
                    minlength: PASSWORD_MIN,
                    hint: "At least {PASSWORD_MIN} characters.",
                }
                Field { id: "phone", label: "Phone (optional)", value: phone, autocomplete: "tel", kind: "tel", maxlength: PHONE_MAX, pattern: PHONE_PATTERN, hint: "So we can reach you about your orders. At least 7 digits." }
                Field { id: "address", label: "Address (optional)", value: address, autocomplete: "street-address", maxlength: ADDRESS_MAX }
                Field { id: "birthday", label: "Birthday (optional)", value: birthday, autocomplete: "bday", kind: "date" }
                button { r#type: "submit", class: "primary", aria_disabled: sending(),
                    if sending() { "Creating account" } else { "Create account" }
                }
            }
            p { "Already have an account? " Link { to: Route::SignIn {}, "Sign in" } }
        }
    }
}

#[component]
pub fn AccountPage() -> Element {
    let session = use_session();
    rsx! {
        document::Title { "Your details | 5H's Distributor" }
        div { class: "form-page",
            h1 { "Your details" }
            match session.state() {
                SessionState::Unknown => rsx! {},
                SessionState::Guest => rsx! {
                    p {
                        SignInLink { "Sign in" }
                        " to see your details."
                    }
                },
                SessionState::SignedIn(user) => rsx! { Details { key: "{user.id}", user } },
            }
        }
    }
}

#[component]
fn Details(user: SessionView) -> Element {
    let session = use_session();
    let phone = use_signal(|| user.phone.clone().unwrap_or_default());
    let mut address = use_signal(|| user.address.clone().unwrap_or_default());
    let mut error = use_signal(|| None::<String>);
    let mut sending = use_signal(|| false);
    // What was saved last, so that the notice goes away on the next edit.
    let mut saved = use_signal(|| None::<(String, String)>);

    let submit = move |event: FormEvent| async move {
        event.prevent_default();
        if sending() {
            return;
        }
        sending.set(true);
        error.set(None);
        let body = UpdateDetailsRequest { address: address(), phone: phone() };
        let result = api::update_details(&body).await;
        sending.set(false);
        match result {
            Ok(user) => {
                saved.set(Some((body.address, body.phone)));
                session.updated(user);
            }
            Err(e) if e.signed_out() => session.signed_out(),
            Err(e) => error.set(Some(e.message)),
        }
    };
    let is_saved = saved() == Some((address(), phone()));

    rsx! {
        p { "{user.first_name} {user.last_name}, signed in as {user.username}." }
        form { onsubmit: submit,
            FormError { message: error() }
            Field { id: "phone", label: "Phone", value: phone, autocomplete: "tel", kind: "tel", maxlength: PHONE_MAX, pattern: PHONE_PATTERN, hint: "So we can reach you about your orders. At least 7 digits." }
            div { class: "field",
                label { r#for: "address", "Address" }
                textarea {
                    id: "address",
                    rows: 3,
                    maxlength: ADDRESS_MAX as i64,
                    autocomplete: "street-address",
                    value: address,
                    oninput: move |event| address.set(event.value()),
                }
            }
            p { class: "hint", "Orders you already placed keep the phone and address they were placed with." }
            button { r#type: "submit", class: "primary", aria_disabled: sending(),
                if sending() { "Saving" } else { "Save" }
            }
            p { role: "status",
                if is_saved { "Saved." }
            }
        }
    }
}

/// Shows the form to guests and a plain notice to someone already signed in.
#[component]
fn FormPage(heading: String, children: Element) -> Element {
    let session = use_session();
    rsx! {
        div { class: "form-page",
            h1 { "{heading}" }
            if let SessionState::SignedIn(user) = session.state() {
                p { "You are signed in as {user.username}." }
                Link { to: Route::home(), "Go to the catalog" }
            } else {
                {children}
            }
        }
    }
}

#[component]
fn FormError(message: Option<String>) -> Element {
    rsx! {
        div { role: "alert",
            if let Some(message) = message {
                p { class: "form-error", "{message}" }
            }
        }
    }
}

#[component]
fn Field(
    id: String,
    label: String,
    mut value: Signal<String>,
    autocomplete: String,
    #[props(default = "text".to_owned())] kind: String,
    #[props(default)] required: bool,
    minlength: Option<usize>,
    maxlength: Option<usize>,
    pattern: Option<String>,
    hint: Option<String>,
    /// Extra control placed beside the input.
    children: Element,
) -> Element {
    let hint_id = hint.as_ref().map(|_| format!("{id}-hint"));
    rsx! {
        div { class: "field",
            label { r#for: "{id}", "{label}" }
            div { class: "field-input",
                input {
                    id: "{id}",
                    name: "{id}",
                    r#type: "{kind}",
                    value,
                    autocomplete: "{autocomplete}",
                    autocapitalize: if id == "username" || id == "password" { "none" },
                    required,
                    minlength: minlength.map(|n| n as i64),
                    maxlength: maxlength.map(|n| n as i64),
                    pattern,
                    // Browsers add this to their "match the requested format" message.
                    title: hint.clone(),
                    aria_describedby: hint_id.clone(),
                    oninput: move |event| value.set(event.value()),
                }
                {children}
            }
            if let Some(hint) = hint.clone() {
                p { id: hint_id.clone(), class: "hint", "{hint}" }
            }
        }
    }
}

#[component]
fn PasswordField(value: Signal<String>, autocomplete: String, minlength: Option<usize>, hint: Option<String>) -> Element {
    let mut visible = use_signal(|| false);
    rsx! {
        Field {
            id: "password",
            label: "Password",
            value,
            autocomplete,
            kind: if visible() { "text" } else { "password" },
            required: true,
            minlength,
            maxlength: PASSWORD_MAX,
            hint,
            button {
                r#type: "button",
                aria_label: if visible() { "Hide password" } else { "Show password" },
                onclick: move |_| visible.toggle(),
                if visible() { "Hide" } else { "Show" }
            }
        }
    }
}
