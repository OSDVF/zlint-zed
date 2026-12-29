use zed_extension_api::{
    self as zed, Command, Extension, LanguageServerId, Result, Worktree, settings::LspSettings,
};

struct ZlintExtension {
    cached_binary_path: Option<String>,
}

impl Extension for ZlintExtension {
    fn new() -> Self {
        Self {
            cached_binary_path: None,
        }
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;

        let binary_path = if let Some(ref binary) = settings.binary {
            if let Some(ref path) = binary.path {
                path.clone()
            } else {
                worktree.which("zlint").ok_or_else(|| {
                    "zlint binary not found in PATH. Please install zlint or configure its path in settings."
                        .to_string()
                })?
            }
        } else {
            worktree.which("zlint").ok_or_else(|| {
                "zlint binary not found in PATH. Please install zlint or configure its path in settings."
                    .to_string()
            })?
        };

        self.cached_binary_path = Some(binary_path.clone());

        let mut args = vec![];
        if let Some(ref binary) = settings.binary {
            if let Some(ref arguments) = binary.arguments {
                args = arguments.clone();
            }
        }

        Ok(Command {
            command: binary_path,
            args,
            env: Default::default(),
        })
    }
}

zed::register_extension!(ZlintExtension);
