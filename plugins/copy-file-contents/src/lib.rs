//! Copy the text of a file attached to a message, from the message's menu.
//!
//! From [Vencord's CopyFileContents](https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyFileContents)
//! by Obsidian and Nuckyz. Vencord puts the button on the file's preview;
//! here it is a row in the message's menu, which asks which file when there
//! are several. A file over 1 MiB is not copied, as Vencord copies only what
//! its preview holds.

use std::cell::RefCell;

use ember::plugin::{
   entities::Message,
   http::{
      FetchError,
      Method,
      Request,
      fetch,
   },
   types::Icon,
   ui::{
      Action,
      Choice,
      MessageAction,
      add_message_action,
      choose,
      copy,
      toast,
   },
};

/// The most a copy takes.
const MOST_BYTES: usize = 1 << 20;
/// Extensions of text files Discord previews, for uploads that came without
/// a text content type.
const TEXT: [&str; 34] = [
   "txt", "md", "log", "csv", "tsv", "json", "jsonc", "yml", "yaml", "toml", "ini", "cfg", "conf",
   "xml", "html", "css", "js", "jsx", "ts", "tsx", "rs", "py", "rb", "go", "java", "kt", "c", "h",
   "cpp", "hpp", "cs", "sh", "ps1", "lua",
];

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

struct File {
   name: String,
   url:  String,
}

fn text_files(message: &Message) -> Vec<File> {
   message
      .attachments()
      .iter()
      .filter_map(|attachment| {
         let name = attachment.filename()?;
         let kind = attachment.content_type().unwrap_or_default();
         let extension = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
         let text = kind.starts_with("text/")
            || extension.is_some_and(|ext| TEXT.contains(&ext.as_str()));
         text.then_some(File {
            name,
            url: attachment.url()?,
         })
      })
      .collect()
}

async fn pick(files: &[File]) -> Option<usize> {
   if files.len() < 2 {
      return Some(0);
   }
   let options = files
      .iter()
      .map(|file| {
         Choice {
            label:  file.name.clone(),
            icon:   None,
            danger: false,
         }
      })
      .collect();
   choose(Some("Which file?".to_owned()), None, options)
      .await
      .map(|at| at as usize)
}

async fn contents(url: &str) -> Result<String, &'static str> {
   let response = fetch(Request {
      method:  Method::Get,
      url:     url.to_owned(),
      headers: Vec::new(),
      body:    None,
   })
   .await
   .map_err(|err| {
      match err {
         FetchError::TooLarge => "The file is too large to copy",
         _ => "Couldn't download the file",
      }
   })?;
   if !(200..300).contains(&response.status) {
      return Err("Couldn't download the file");
   }
   if response.body.len() > MOST_BYTES {
      return Err("The file is too large to copy");
   }
   String::from_utf8(response.body).map_err(|_| "The file isn't text")
}

struct CopyFileContents;

#[ember_sdk::plugin(
   grants: [http],
   description: "Copy the text of a file attached to a message",
   version: "1.0.0",
   author: "Ember, based on Vencord's CopyFileContents by Obsidian and Nuckyz",
)]
impl Plugin for CopyFileContents {
   async fn init() -> Result<(), String> {
      let action = add_message_action(0, &MessageAction {
         row:         Choice {
            label:  "Copy File Contents".to_owned(),
            icon:   Some(Icon::Mana("CopyIcon".to_owned())),
            danger: false,
         },
         priority:    0,
         conditional: true,
         children:    Vec::new(),
      })
      .map_err(|err| err.name())?;
      ACTION.set(Some(action));
      Ok(())
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      !text_files(message).is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let files = text_files(message);
      let Some(file) = pick(&files).await.and_then(|at| files.get(at)) else {
         return;
      };
      match contents(&file.url).await {
         Ok(text) => {
            copy(&text);
            toast("Copied the file's contents");
         },
         Err(why) => toast(why),
      }
   }
}
