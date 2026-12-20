mod api;
mod app;
mod data;
mod model;
mod storage;
mod sync;
mod theme;
mod tools;
mod ui;

fn main() -> iced::Result {
    iced::application(app::App::boot, app::App::update, app::App::view)
        .title("Pokutil")
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(1280.0, 820.0),
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "pokutil".to_string(),
                ..Default::default()
            },
            ..Default::default()
        })
        .exit_on_close_request(false)
        .run()
}
