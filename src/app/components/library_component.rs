use super::AppComponent;
use crate::app::App;
use crate::UiCommand::PlaylistAddItem;

pub struct LibraryComponent;

impl AppComponent for LibraryComponent {
    type Context = App;

    fn add(ctx: &mut Self::Context, ui: &mut eframe::egui::Ui) {
        eframe::egui::ScrollArea::both().show(ui, |ui| {
            eframe::egui::CollapsingHeader::new(eframe::egui::RichText::new("All Music"))
                .default_open(true)
                .show(ui, |ui| {
                    let ui_tx = ctx.ui_tx.as_ref().unwrap();
                    for container in &ctx.library.view().containers {
                        let items = &container.items;

                        let library_group = eframe::egui::CollapsingHeader::new(
                            eframe::egui::RichText::new(&container.name),
                        )
                        .default_open(false)
                        .show(ui, |ui| {
                            for item in &container.items {
                                let item_label = ui.add(
                                    eframe::egui::Label::new(eframe::egui::RichText::new(
                                        item.title().unwrap_or("?".to_string()),
                                    ))
                                    .sense(eframe::egui::Sense::click()),
                                );

                                if item_label.double_clicked() {
                                    let msg = PlaylistAddItem(item.clone());
                                    ui_tx.send(msg).expect("failed to send playlist item");
                                }
                            }
                        });

                        if library_group.header_response.double_clicked() {
                            for item in items {
                                let msg = PlaylistAddItem(item.clone());
                                ui_tx.send(msg).expect("failed to send playlist item");
                            }
                        }
                    }
                });
        });
    }
}
