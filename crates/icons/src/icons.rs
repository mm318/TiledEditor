use std::sync::Arc;

use serde::{Deserialize, Serialize};
use strum::{EnumIter, EnumString, IntoStaticStr};

#[derive(
    Debug, PartialEq, Eq, Copy, Clone, EnumIter, EnumString, IntoStaticStr, Serialize, Deserialize,
)]
#[strum(serialize_all = "snake_case")]
pub enum IconName {
    AcpRegistry,
    AiAnthropic,
    AiAnthropicCompat,
    AiBedrock,
    AiClaude,
    AiDeepSeek,
    AiGemini,
    AiGoogle,
    AiLlamaCpp,
    AiLmStudio,
    AiMistral,
    AiOllama,
    AiOpenAi,
    AiOpenAiCompat,
    AiOpenAiGptSub,
    AiOpenCode,
    AiOpenRouter,
    AiVercel,
    AiXAi,
    AiCodecraft,
    Archive,
    ArrowCircle,
    ArrowDown,
    ArrowDownRight,
    ArrowLeft,
    ArrowRight,
    ArrowRightLeft,
    ArrowUp,
    ArrowUpRight,
    AtSign,
    AudioOff,
    Backspace,
    Bell,
    BellDot,
    BellOff,
    BellRing,
    Bitbucket,
    Blocks,
    Bookmark,
    BoltFilled,
    BoltOutlined,
    Book,
    Box,
    Canvas,
    CaseSensitive,
    Chat,
    Check,
    CheckDouble,
    ChevronDown,
    ChevronDownUp,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronUpDown,
    Circle,
    CircleHelp,
    Clock,
    Close,
    Code,
    Codeberg,
    Command,
    Compact,
    Control,
    Copilot,
    Copy,
    CountdownTimer,
    Crosshair,
    CursorIBeam,
    Dash,
    Debug,
    Delete,
    DiffSplit,
    DiffSplitAuto,
    DiffUnified,
    Download,
    EditorAtom,
    EditorCursor,
    EditorEmacs,
    EditorJetBrains,
    EditorSublime,
    EditorVsCode,
    Ellipsis,
    Envelope,
    Eraser,
    Escape,
    Exit,
    ExpandDown,
    ExpandUp,
    ExpandVertical,
    Eye,
    EyeOff,
    FastForward,
    FastForwardOff,
    FastForwardUltrafast,
    File,
    FileDoc,
    FileIgnored,
    FileLock,
    FileMarkdown,
    FileMultiple,
    FileRust,
    FileTextFilled,
    FileTextOutlined,
    FileToml,
    Filter,
    FilterFunnel,
    Folder,
    FolderAdd,
    FolderInclude,
    FolderOpen,
    FolderSearch,
    Font,
    FontSize,
    FontWeight,
    Forgejo,
    ForwardArrow,
    ForwardArrowUp,
    GenericClose,
    GenericMaximize,
    GenericMinimize,
    GenericRestore,
    Gerrit,
    GitBranch,
    GitCommit,
    GitWorktree,
    Gitea,
    Github,
    Gitlab,
    Hash,
    HistoryRerun,
    Image,
    Info,
    Json,
    Keyboard,
    LineHeight,
    Link,
    Linux,
    ListCollapse,
    ListTodo,
    ListX,
    LoadCircle,
    Lock,
    LockOff,
    MagnifyingGlass,
    Maximize,
    Menu,
    MicMute,
    Minimize,
    Option,
    PageDown,
    PageUp,
    Paperclip,
    Pause,
    Pencil,
    PencilUnavailable,
    Person,
    Pin,
    PlayFilled,
    PlayOutlined,
    Plus,
    Public,
    QueueMessage,
    Quote,
    Reader,
    RefreshTitle,
    Regex,
    ReplNeutral,
    Replace,
    ReplaceAll,
    ReplaceNext,
    ReplyArrowRight,
    Return,
    RotateCcw,
    RotateCw,
    Scissors,
    Screen,
    SelectAll,
    Send,
    Server,
    Settings,
    Share,
    Shift,
    Slash,
    Sourcehut,
    Space,
    Sparkle,
    Split,
    SquareDot,
    SquareMinus,
    SquarePlus,
    SquareR,
    Star,
    StarFilled,
    Stop,
    Tab,
    Table,
    Terminal,
    TextWrap,
    TextUnwrap,
    ThinkingMode,
    ThinkingModeOff,
    ThisWindow,
    Thread,
    ThreadFromSummary,
    ThreadsSidebarLeftClosed,
    ThreadsSidebarLeftOpen,
    TodoComplete,
    TodoPending,
    TodoProgress,
    ToolDeleteFile,
    ToolHammer,
    ToolPencil,
    ToolSearch,
    ToolTerminal,
    ToolThink,
    ToolWeb,
    Trash,
    Triangle,
    Undo,
    UserArrowUp,
    UserRoundPen,
    Warning,
    WholeWord,
    XCircle,
    XCircleFilled,
    CodecraftAgent,
    CodecraftAgentTwo,
    CodecraftAssistant,
    CodecraftSrcCustom,
    CodecraftSrcExtension,
}

impl IconName {
    /// Returns the path to this icon.
    pub fn path(&self) -> Arc<str> {
        let file_stem: &'static str = self.into();
        format!("icons/{file_stem}.svg").into()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use strum::{IntoEnumIterator as _, ParseError};

    use crate::IconName;

    #[test]
    fn test_all_icons_exist() {
        let asset_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");

        for icon in IconName::iter() {
            let icon_path = asset_path.join(&*icon.path());
            assert!(
                icon_path.exists(),
                "Icon {icon:?} does not exist at {icon_path:?}",
            );
        }
    }

    #[test]
    fn test_no_dangling_icons() -> Result<(), ParseError> {
        let icons_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons");

        for entry in std::fs::read_dir(&icons_dir).expect("failed to read icons directory") {
            let path = entry.expect("failed to read icons directory entry").path();
            if path.extension().is_none_or(|extension| extension != "svg") {
                continue;
            }
            let file_stem = path
                .file_stem()
                .and_then(|file_stem| file_stem.to_str())
                .expect("icon file name is not valid UTF-8");

            file_stem.parse::<IconName>()?;
        }

        Ok(())
    }
}
