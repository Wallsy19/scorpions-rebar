//! Where the program may go. These are the rules that keep people's files safe, kept apart from
//! Windows so that every one of them is tested: what is not on this list cannot be picked.

pub const MB: u64 = 1 << 20;
pub const GB: u64 = 1 << 30;

/// The size of a partition made for the program: room for it and for Windows' start files.
pub const NEW: u64 = 512 * MB;
/// Anything smaller is not offered.
pub const SMALLEST: u64 = 128 * MB;
/// The biggest FAT32 that Windows' own tool formats.
pub const FAT32_MAX: u64 = 32 * GB;
/// A drive that gives room for a new partition keeps at least this much free.
pub const KEEP_FREE: u64 = 5 * GB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    Usb,
    /// SATA, NVMe, SAS, SCSI, RAID: a drive in the PC.
    Internal,
    /// A disk image that Windows shows as a drive. Never offered; the tests use it.
    Virtual,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Mbr(u32),
    Gpt([u8; 16]),
    /// No partition table, or one that does not tell the whole truth: no place for new partitions.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An ordinary partition for files.
    Data,
    /// The box that holds an old disk's "logical" partitions.
    Extended,
    /// Start, recovery, reserved and Linux partitions, and everything unknown.
    Special,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contents {
    Empty,
    /// This program is on it already.
    Ours,
    /// The first few names, and how many more there are.
    Files(Vec<String>, usize),
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub letter: char,
    pub label: String,
    /// As Windows names it: FAT32, NTFS, exFAT. Empty if Windows cannot read it.
    pub fs: String,
    pub free: u64,
    /// Windows runs from it, or this setup does.
    pub in_use: bool,
    /// BitLocker or device encryption. `None`: could not be seen.
    pub encrypted: Option<bool>,
    /// Another Windows sleeps on it (hibernation, Fast Startup) and expects to find it as it was.
    pub asleep: bool,
    pub contents: Contents,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub offset: u64,
    pub size: u64,
    pub kind: Kind,
    /// The partition an old-way PC starts from.
    pub active: bool,
    /// Inside an extended partition.
    pub logical: bool,
    pub volume: Option<Volume>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub number: u32,
    pub name: String,
    pub serial: String,
    pub bus: Bus,
    pub removable: bool,
    pub size: u64,
    pub style: Style,
    /// Where partitions may lie: first byte and the byte after the last.
    pub usable: (u64, u64),
    pub parts: Vec<Part>,
    /// Spanned, striped or otherwise not a plain disk.
    pub dynamic: bool,
}

/// Which disks count as sticks and which as drives in the PC.
#[derive(Clone, Copy)]
pub struct Rules {
    pub stick: fn(&Disk) -> bool,
    pub drive: fn(&Disk) -> bool,
}

/// The real ones. A USB hard drive is neither: people keep their backups there.
pub const RULES: Rules = Rules {
    stick: |d| d.bus == Bus::Usb && d.removable,
    drive: |d| d.bus == Bus::Internal && !d.removable,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The program is there already: replace its files, touch nothing else.
    Update { letter: char },
    /// Erase the stick, make one FAT32 partition of this size.
    Stick { size: u64 },
    /// An empty FAT32 partition: only copy.
    Fill { letter: char },
    /// An empty partition of another kind: format it as FAT32.
    Format { letter: char },
    /// Make a new partition: from unused space, or from this drive's free space.
    Create { shrink: Option<char> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub action: Action,
    /// The disk as it was when the list was made. It must still be the same when the work starts.
    pub disk: u32,
    pub identity: Identity,
    pub title: String,
    pub detail: String,
    /// On a stick, or on a partition of a drive in the PC.
    pub stick: bool,
}

/// What must not have changed between the list and the work: another stick in the same slot gets
/// the same number from Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    name: String,
    serial: String,
    size: u64,
    style: Style,
    parts: Vec<(u64, u64, Option<(char, String, Contents)>)>,
}

/// Whose contents belong to the identity; the disk and where its partitions lie always do.
#[derive(Clone, Copy)]
enum Watch {
    Everything,
    Only(char),
    Layout,
}

impl Identity {
    /// On a drive that Windows runs from, files come and go in its root folder: there only the
    /// partition that gets changed has to hold the same as before.
    fn of(d: &Disk, watch: Watch) -> Identity {
        Identity {
            name: d.name.clone(),
            serial: d.serial.clone(),
            size: d.size,
            style: d.style,
            parts: d
                .parts
                .iter()
                .map(|p| {
                    let v = p.volume.as_ref().filter(|v| match watch {
                        Watch::Everything => true,
                        Watch::Only(letter) => v.letter == letter,
                        Watch::Layout => false,
                    });
                    (p.offset, p.size, v.map(|v| (v.letter, v.fs.clone(), v.contents.clone())))
                })
                .collect(),
        }
    }

    /// The same device, whatever is on it by now.
    pub fn same_disk(&self, d: &Disk) -> bool {
        self.name == d.name && self.serial == d.serial && self.size == d.size
    }
}

/// `7.5 GB`, `512 MB`: counted as Windows counts.
pub fn size(bytes: u64) -> String {
    if bytes >= 100 * GB {
        format!("{} GB", (bytes + GB / 2) / GB)
    } else if bytes >= GB {
        let tenths = (bytes * 10 + GB / 2) / GB;
        if tenths % 10 == 0 { format!("{} GB", tenths / 10) } else { format!("{}.{} GB", tenths / 10, tenths % 10) }
    } else {
        format!("{} MB", bytes / MB)
    }
}

/// The space no partition uses, biggest piece first wins. On an MBR disk nothing can start past 2 TB.
fn gap(d: &Disk) -> u64 {
    let mut used: Vec<(u64, u64)> = d.parts.iter().filter(|p| !p.logical).map(|p| (p.offset, p.offset + p.size)).collect();
    used.sort();
    let end = match d.style {
        Style::Mbr(_) => d.usable.1.min(2048 * GB),
        _ => d.usable.1,
    };
    let (mut at, mut best) = (d.usable.0, 0);
    for (from, to) in used.into_iter().chain([(end, end)]) {
        best = best.max(from.min(end).saturating_sub(at));
        at = at.max(to);
    }
    best
}

fn named(v: &Volume) -> String {
    if v.label.is_empty() { format!("{}:", v.letter) } else { format!("{}: \"{}\"", v.letter, v.label) }
}

/// "Photos, notes.txt and 12 more".
pub fn listed(names: &[String], more: usize) -> String {
    let all = names.join(", ");
    if more == 0 { all } else { format!("{all} and {more} more") }
}

/// Everything the program may be put on. The partition Windows runs from is always in use: it is
/// never offered as a place, only as one that can give room.
pub fn targets(disks: &[Disk], rules: &Rules) -> Vec<Target> {
    let mut updates = Vec::new();
    let mut sticks = Vec::new();
    let mut empties = Vec::new();
    let mut news = Vec::new();

    for d in disks {
        let stick = (rules.stick)(d);
        if d.dynamic || !(stick || (rules.drive)(d)) {
            continue;
        }
        let target = |action: Action, watch: Watch, title: String, detail: String| Target {
            action,
            disk: d.number,
            identity: Identity::of(d, watch),
            title,
            detail,
            stick,
        };

        // Partitions with a letter, on either kind.
        for p in d.parts.iter().filter(|p| p.kind == Kind::Data && p.size >= SMALLEST) {
            let Some(v) = &p.volume else { continue };
            let what = if stick { "USB stick" } else { "partition" };
            let title = format!("{} {what}, {}, on {}", named(v), size(p.size), d.name);
            if v.contents == Contents::Ours && v.fs == "FAT32" {
                let detail = "Scorpion's Rebar is on it already: only its files are replaced, nothing is erased.".into();
                updates.push(target(Action::Update { letter: v.letter }, Watch::Only(v.letter), title, detail));
                continue;
            }
            // `active`: the old-way start partition can look empty, as its files are hidden ones.
            if stick || v.in_use || p.active || v.encrypted == Some(true) || v.contents != Contents::Empty {
                continue;
            }
            if v.fs == "FAT32" {
                let detail = "Empty. The files are copied onto it; nothing is erased.".into();
                empties.push(target(Action::Fill { letter: v.letter }, Watch::Only(v.letter), title, detail));
            } else if p.size <= FAT32_MAX && !v.fs.is_empty() {
                let detail = format!("Empty. Formatted as FAT32 first (it is {} now).", v.fs);
                empties.push(target(Action::Format { letter: v.letter }, Watch::Only(v.letter), title, detail));
            }
        }

        if stick {
            if d.size < SMALLEST || d.parts.iter().any(|p| p.volume.as_ref().is_some_and(|v| v.in_use)) {
                continue;
            }
            let letters: Vec<String> = d.parts.iter().filter_map(|p| p.volume.as_ref()).map(named).collect();
            let title = match letters.is_empty() {
                true => format!("USB stick {}, {}", d.name, size(d.size)),
                false => format!("{} USB stick {}, {}", letters.join(" "), d.name, size(d.size)),
            };
            let detail = format!("The whole stick is ERASED. {}", on_it(d));
            // One partition, whatever the stick had: some sticks come with several.
            let size = if d.size > FAT32_MAX { FAT32_MAX - 64 * MB } else { 0 };
            sticks.push(target(Action::Stick { size }, Watch::Everything, title, detail));
            continue;
        }

        // Help to make an empty one. An MBR disk has room for four entries.
        // Without any partition, a disk may be in use whole, by Linux for one.
        if d.style == Style::None || d.parts.is_empty() {
            continue;
        }
        if matches!(d.style, Style::Mbr(_)) && d.parts.iter().filter(|p| !p.logical).count() >= 4 {
            continue;
        }
        let title = format!("Make a new {} partition on {}", size(NEW), d.name);
        if gap(d) >= NEW + 2 * MB {
            let detail = "From space on this drive that no partition uses. No file is touched.".into();
            news.push(target(Action::Create { shrink: None }, Watch::Layout, title, detail));
            continue;
        }
        let giver = d
            .parts
            .iter()
            .filter(|p| p.kind == Kind::Data && !p.logical)
            .filter_map(|p| p.volume.as_ref())
            .filter(|v| v.fs == "NTFS" && v.encrypted == Some(false) && !v.asleep && v.free >= NEW + KEEP_FREE)
            .max_by_key(|v| v.free);
        if let Some(v) = giver {
            let detail = format!("{} gives {} of its free space and keeps all its files.", named(v), size(NEW));
            news.push(target(Action::Create { shrink: Some(v.letter) }, Watch::Layout, title, detail));
        }
    }
    [updates, sticks, empties, news].concat()
}

/// What a stick holds, so that people see which one it is.
fn on_it(d: &Disk) -> String {
    let volumes: Vec<&Volume> = d.parts.iter().filter_map(|p| p.volume.as_ref()).collect();
    let mut names = Vec::new();
    let mut rest = 0;
    for v in &volumes {
        match &v.contents {
            Contents::Files(n, more) => {
                names.extend(n.iter().cloned());
                rest += more;
            }
            Contents::Ours => names.push("Scorpion's Rebar".into()),
            _ => (),
        }
    }
    if d.parts.is_empty() {
        return "Windows sees nothing on it: it is blank, or holds something Windows cannot read.".into();
    }
    let strange = d.parts.iter().any(|p| match &p.volume {
        None => p.kind != Kind::Extended,
        Some(v) => v.contents == Contents::Unreadable,
    });
    match (names.is_empty(), strange) {
        (false, false) => format!("On it now: {}", listed(&names, rest)),
        (false, true) => format!("On it now: {}, and a part that Windows cannot read", listed(&names, rest)),
        (true, true) => "It holds something that Windows cannot read.".into(),
        (true, false) => "It is empty now.".into(),
    }
}
