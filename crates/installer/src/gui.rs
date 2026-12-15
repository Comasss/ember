//! The installer's window: pick the Discord install and the channel, then
//! install, repair or uninstall. The work runs on its own thread and reports
//! each step in the log below the buttons.

use std::{
   path::PathBuf,
   sync::{
      Arc,
      mpsc,
   },
};

use eframe::egui;

use crate::{
   cli::{
      Action,
      Channel,
      Failure,
   },
   fetch::Releases,
   manifest::Manifest,
   ops::{
      self,
      Platform,
   },
};

type Shared = Arc<dyn Platform + Send + Sync>;

enum Message {
   Log(String),
   Done(Result<(), Failure>),
}

struct App {
   platform:  Shared,
   installed: Option<Manifest>,
   installs:  Vec<PathBuf>,
   /// The Discord folder, typed or picked; empty to let Ember find it.
   discord:   String,
   channel:   Channel,
   keep_data: bool,
   log:       Vec<String>,
   outcome:   Option<Result<(), String>>,
   working:   Option<mpsc::Receiver<Message>>,
}

impl App {
   fn new(platform: Shared) -> Self {
      let mut app = Self {
         installs: platform.installs(),
         platform,
         installed: None,
         discord: String::new(),
         channel: Channel::Stable,
         keep_data: true,
         log: Vec::new(),
         outcome: None,
         working: None,
      };
      app.refresh();
      app
   }

   /// Reads the install there now.
   fn refresh(&mut self) {
      match ops::status(&*self.platform) {
         Ok(installed) => self.installed = installed,
         Err(failure) => self.log.push(failure.message),
      }
      if let Some(installed) = &self.installed {
         self.channel = installed.channel;
         if let Some(discord) = &installed.discord {
            self.discord = discord.display().to_string();
         }
      }
      if self.discord.is_empty()
         && let Some(first) = self.installs.first()
      {
         self.discord = first.display().to_string();
      }
   }

   fn start(&mut self, action: Action, ctx: &egui::Context) {
      let (send, receive) = mpsc::channel();
      let platform = Arc::clone(&self.platform);
      let discord = Some(self.discord.trim()).filter(|path| !path.is_empty()).map(PathBuf::from);
      let (channel, keep_data) = (self.channel, self.keep_data);
      let ctx = ctx.clone();
      self.log.clear();
      self.outcome = None;
      self.working = Some(receive);
      std::thread::spawn(move || {
         let log = |line: &str| {
            let _ = send.send(Message::Log(line.to_owned()));
            ctx.request_repaint();
         };
         let me = std::env::current_exe().ok();
         let result = match action {
            Action::Uninstall => ops::uninstall(&*platform, keep_data, me.as_deref(), &log),
            Action::Install | Action::Repair => {
               Releases::from_env().map_err(Failure::failed).and_then(|releases| {
                  if action == Action::Repair {
                     ops::repair(&*platform, &releases, me.as_deref(), &log).map(drop)
                  } else {
                     let discord = discord.as_deref();
                     ops::install(&*platform, &releases, channel, discord, me.as_deref(), &log)
                        .map(drop)
                  }
               })
            },
         };
         let _ = send.send(Message::Done(result));
         ctx.request_repaint();
      });
   }

   fn receive(&mut self) {
      let Some(working) = &self.working else {
         return;
      };
      let mut done = false;
      while let Ok(message) = working.try_recv() {
         match message {
            Message::Log(line) => self.log.push(line),
            Message::Done(result) => {
               self.outcome = Some(result.map_err(|failure| failure.message));
               done = true;
            },
         }
      }
      if done {
         self.working = None;
         self.refresh();
      }
   }
}

impl eframe::App for App {
   fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
      self.receive();
      let busy = self.working.is_some();
      egui::CentralPanel::default().show(ui, |ui| {
         ui.heading("Ember");
         ui.label("Plugins for Discord Phoenix. Ember never changes Discord's own files.");
         ui.add_space(8.0);
         match &self.installed {
            Some(installed) => ui.label(format!(
               "Installed, on the {} channel, by installer {}.",
               installed.channel.name(),
               installed.installer
            )),
            None => ui.label("Ember is not installed."),
         };
         ui.separator();

         ui.add_enabled_ui(!busy, |ui| {
            ui.label("Discord Phoenix");
            if !self.installs.is_empty() {
               egui::ComboBox::from_id_salt("installs")
                  .selected_text("Found on this computer")
                  .width(ui.available_width())
                  .show_ui(ui, |ui| {
                     for app in &self.installs {
                        let path = app.display().to_string();
                        ui.selectable_value(&mut self.discord, path.clone(), path);
                     }
                  });
            }
            ui.add(
               egui::TextEdit::singleline(&mut self.discord)
                  .hint_text("Its folder; leave empty to let Ember find it")
                  .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
               ui.label("Channel");
               ui.radio_value(&mut self.channel, Channel::Stable, "Stable");
               ui.radio_value(&mut self.channel, Channel::Prerelease, "Prerelease")
                  .on_hover_text("Built from every change on main. It can break.");
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
               let install = if self.installed.is_some() { "Update" } else { "Install" };
               if ui.button(install).clicked() {
                  self.start(Action::Install, ui.ctx());
               }
               if self.installed.is_some() {
                  if ui.button("Repair").on_hover_text("Install again as it was").clicked() {
                     self.start(Action::Repair, ui.ctx());
                  }
                  if ui.button("Uninstall").clicked() {
                     self.start(Action::Uninstall, ui.ctx());
                  }
                  ui.checkbox(&mut self.keep_data, "Keep plugins and settings");
               }
            });
         });

         ui.separator();
         if busy {
            ui.horizontal(|ui| {
               ui.spinner();
               ui.label("Working...");
            });
         }
         match &self.outcome {
            Some(Ok(())) => {
               ui.colored_label(ui.visuals().widgets.active.fg_stroke.color, "Done.");
            },
            Some(Err(message)) => {
               ui.colored_label(ui.visuals().error_fg_color, message);
            },
            None => {},
         }
         egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
            for line in &self.log {
               ui.monospace(line);
            }
         });
      });
   }
}

/// Opens the window and returns once it closes.
pub fn run(platform: Shared) -> Result<(), String> {
   let options = eframe::NativeOptions {
      viewport: egui::ViewportBuilder::default()
         .with_title("Ember Installer")
         .with_inner_size([560.0, 420.0])
         .with_min_inner_size([420.0, 300.0]),
      ..Default::default()
   };
   eframe::run_native(
      "Ember Installer",
      options,
      Box::new(move |_| Ok(Box::new(App::new(platform)))),
   )
   .map_err(|err| err.to_string())
}
