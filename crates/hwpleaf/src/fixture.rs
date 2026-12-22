pub(crate) fn compound(name: &str, data: &[u8]) -> Vec<u8> {
    compound_streams(&[(name, data)])
}

pub(crate) fn compound_streams(streams: &[(&str, &[u8])]) -> Vec<u8> {
    const SECTOR: usize = 512;
    const MINI: usize = 64;
    const CUTOFF: usize = 4096;
    const END: u32 = 0xFFFF_FFFE;
    const FREE: u32 = 0xFFFF_FFFF;
    const FAT_SECTOR: u32 = 0xFFFF_FFFD;
    let index = |value: usize| u32::try_from(value).unwrap();
    let mut mini_stream = Vec::new();
    let mut mini_fat: Vec<u32> = Vec::new();
    let mut regular = Vec::new();
    let mut placed = Vec::new();
    for (_, data) in streams {
        let small = data.len() < CUTOFF;
        let unit = if small { MINI } else { SECTOR };
        let count = data.len().div_ceil(unit).max(1);
        let mut padded = data.to_vec();
        padded.resize(count * unit, 0);
        if small {
            let start = mini_fat.len();
            mini_fat.extend((0..count).map(|step| {
                if step + 1 == count {
                    END
                } else {
                    index(start + step + 1)
                }
            }));
            mini_stream.extend(padded);
            placed.push((true, start, count));
        } else {
            placed.push((false, regular.len() / SECTOR, count));
            regular.extend(padded);
        }
    }
    let mut storages: Vec<String> = Vec::new();
    for (name, _) in streams {
        let parts: Vec<&str> = name.split('/').collect();
        for depth in 1..parts.len() {
            let path = parts[..depth].join("/");
            if !storages.contains(&path) {
                storages.push(path);
            }
        }
    }
    let directory = (streams.len() + storages.len() + 1).div_ceil(SECTOR / 128);
    let mini_fat_sectors = (mini_fat.len() * 4).div_ceil(SECTOR);
    let mini_sectors = mini_stream.len().div_ceil(SECTOR);
    let regular_sectors = regular.len() / SECTOR;
    let rest = directory + mini_fat_sectors + mini_sectors + regular_sectors;
    let mut fat_sectors = 1;
    while fat_sectors * (SECTOR / 4) < fat_sectors + rest {
        fat_sectors += 1;
    }
    let first_directory = fat_sectors;
    let first_mini_fat = first_directory + directory;
    let first_mini = first_mini_fat + mini_fat_sectors;
    let first_regular = first_mini + mini_sectors;
    let mut fat = vec![FREE; fat_sectors * SECTOR / 4];
    fat[..fat_sectors].fill(FAT_SECTOR);
    let chain = |fat: &mut Vec<u32>, start: usize, count: usize| {
        for step in 0..count {
            fat[start + step] = if step + 1 == count {
                END
            } else {
                index(start + step + 1)
            };
        }
    };
    chain(&mut fat, first_directory, directory);
    chain(&mut fat, first_mini_fat, mini_fat_sectors);
    chain(&mut fat, first_mini, mini_sectors);
    for (small, start, count) in &placed {
        if !small {
            chain(&mut fat, first_regular + start, *count);
        }
    }
    let mut file = vec![0u8; SECTOR];
    file[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let put = |file: &mut Vec<u8>, at: usize, value: u32| {
        file[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    file[0x18..0x1A].copy_from_slice(&0x3Eu16.to_le_bytes());
    file[0x1A..0x1C].copy_from_slice(&3u16.to_le_bytes());
    file[0x1C..0x1E].copy_from_slice(&0xFFFEu16.to_le_bytes());
    file[0x1E..0x20].copy_from_slice(&9u16.to_le_bytes());
    file[0x20..0x22].copy_from_slice(&6u16.to_le_bytes());
    put(&mut file, 0x2C, index(fat_sectors));
    put(&mut file, 0x30, index(first_directory));
    put(&mut file, 0x38, index(CUTOFF));
    put(
        &mut file,
        0x3C,
        if mini_fat_sectors > 0 {
            index(first_mini_fat)
        } else {
            END
        },
    );
    put(&mut file, 0x40, index(mini_fat_sectors));
    put(&mut file, 0x44, END);
    for slot in 0..109 {
        let value = if slot < fat_sectors {
            index(slot)
        } else {
            FREE
        };
        put(&mut file, 0x4C + slot * 4, value);
    }
    for value in fat {
        file.extend_from_slice(&value.to_le_bytes());
    }
    let entry = |name: &str, kind: u8, start: u32, size: usize| {
        let mut entry = vec![0u8; 128];
        let units: Vec<u16> = name.encode_utf16().chain([0]).collect();
        for (index, unit) in units.iter().enumerate() {
            entry[index * 2..index * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
        entry[0x40..0x42].copy_from_slice(&u16::try_from(units.len() * 2).unwrap().to_le_bytes());
        entry[0x42] = kind;
        entry[0x44..0x50].fill(0xFF);
        entry[0x74..0x78].copy_from_slice(&start.to_le_bytes());
        entry[0x78..0x7C].copy_from_slice(&u32::try_from(size).unwrap().to_le_bytes());
        entry
    };
    let entries = entry(
        "Root Entry",
        5,
        if mini_sectors > 0 {
            index(first_mini)
        } else {
            END
        },
        mini_stream.len(),
    );
    let mut tree: Vec<Vec<u8>> = vec![entries];
    let mut paths: Vec<String> = vec![String::new()];
    let mut last_child: Vec<Option<usize>> = vec![None];
    let mut attach = |tree: &mut Vec<Vec<u8>>,
                      paths: &mut Vec<String>,
                      path: &str,
                      item: Vec<u8>| {
        let parent_path = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let parent = paths.iter().position(|known| known == parent_path).unwrap();
        let at = tree.len();
        match last_child[parent] {
            Some(previous) => tree[previous][0x48..0x4C].copy_from_slice(&index(at).to_le_bytes()),
            None => tree[parent][0x4C..0x50].copy_from_slice(&index(at).to_le_bytes()),
        }
        last_child[parent] = Some(at);
        last_child.push(None);
        tree.push(item);
        paths.push(path.to_string());
    };
    for storage in &storages {
        let name = storage.rsplit('/').next().unwrap();
        attach(&mut tree, &mut paths, storage, entry(name, 1, 0, 0));
    }
    for ((name, data), (small, start, _)) in streams.iter().zip(&placed) {
        let start = if *small {
            index(*start)
        } else {
            index(first_regular + start)
        };
        let leaf = name.rsplit('/').next().unwrap();
        attach(
            &mut tree,
            &mut paths,
            name,
            entry(leaf, 2, start, data.len()),
        );
    }
    let mut entries: Vec<u8> = tree.concat();
    entries.resize(directory * SECTOR, 0);
    file.extend(entries);
    let mut mini_fat_bytes: Vec<u8> = mini_fat
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    mini_fat_bytes.resize(mini_fat_sectors * SECTOR, 0xFF);
    file.extend(mini_fat_bytes);
    mini_stream.resize(mini_sectors * SECTOR, 0);
    file.extend(mini_stream);
    file.extend(regular);
    file
}

const FLAG_COMPRESSED: u32 = 1;

pub(crate) fn record(tag: u16, level: u16, data: &[u8]) -> Vec<u8> {
    let size = u32::try_from(data.len()).unwrap();
    let mut out = Vec::new();
    let head = u32::from(tag) | (u32::from(level) << 10);
    if size >= 0xFFF {
        out.extend_from_slice(&(head | (0xFFF << 20)).to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
    } else {
        out.extend_from_slice(&(head | (size << 20)).to_le_bytes());
    }
    out.extend_from_slice(data);
    out
}

pub(crate) fn shift(records: &[u8], by: u16) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 4 <= records.len() {
        let head = u32::from_le_bytes(records[at..at + 4].try_into().unwrap());
        let mut size = (head >> 20) as usize;
        let mut start = at + 4;
        if size == 0xFFF {
            size = u32::from_le_bytes(records[start..start + 4].try_into().unwrap()) as usize;
            start += 4;
        }
        let tag = u16::try_from(head & 0x3FF).unwrap();
        let level = u16::try_from((head >> 10) & 0x3FF).unwrap();
        out.extend(record(tag, level + by, &records[start..start + size]));
        at = start + size;
    }
    out
}

pub(crate) fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn counted(text: &str) -> Vec<u8> {
    let mut out = u16::try_from(text.encode_utf16().count())
        .unwrap()
        .to_le_bytes()
        .to_vec();
    out.extend(utf16(text));
    out
}

pub(crate) fn id(name: &[u8; 4]) -> [u8; 4] {
    u32::from_be_bytes(*name).to_le_bytes()
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Shapes {
    pub(crate) char_shapes: Vec<Vec<u8>>,
    pub(crate) para_shapes: Vec<Vec<u8>>,
    pub(crate) styles: Vec<Vec<u8>>,
    pub(crate) numberings: Vec<Vec<u8>>,
    pub(crate) bullets: Vec<Vec<u8>>,
    pub(crate) bin_data: Vec<Vec<u8>>,
}

pub(crate) fn char_shape(attributes: u32) -> Vec<u8> {
    let mut data = vec![0u8; 74];
    data[46..50].copy_from_slice(&attributes.to_le_bytes());
    data
}

pub(crate) const BOLD: u32 = 1 << 1;
pub(crate) const ITALIC: u32 = 1;
pub(crate) const UNDERLINE: u32 = 1 << 2;
pub(crate) const STRIKE: u32 = 3 << 18;
pub(crate) const SUPERSCRIPT: u32 = 1 << 15;
pub(crate) const SUBSCRIPT: u32 = 1 << 16;

pub(crate) fn para_shape(kind: u32, level: u32, reference: u16) -> Vec<u8> {
    para_shape_with(kind, level, reference, 0)
}

pub(crate) fn para_shape_with(kind: u32, level: u32, reference: u16, extra: u32) -> Vec<u8> {
    let mut data = vec![0u8; 54];
    let attributes = (kind << 23) | (level << 25) | extra;
    data[0..4].copy_from_slice(&attributes.to_le_bytes());
    data[30..32].copy_from_slice(&reference.to_le_bytes());
    data
}

pub(crate) fn style(name: &str, english: &str, para_shape: u16, char_shape: u16) -> Vec<u8> {
    let mut data = counted(name);
    data.extend(counted(english));
    data.extend([0, 0, 0, 0]);
    data.extend(para_shape.to_le_bytes());
    data.extend(char_shape.to_le_bytes());
    data
}

pub(crate) fn numbering(levels: &[(&str, u32)]) -> Vec<u8> {
    let mut data = Vec::new();
    for (format, number) in levels {
        data.extend((number << 5).to_le_bytes());
        data.extend([0u8; 8]);
        data.extend(counted(format));
    }
    for _ in levels.len()..7 {
        data.extend([0u8; 12]);
        data.extend(counted(""));
    }
    data.extend(1u16.to_le_bytes());
    for _ in 0..7 {
        data.extend(1u32.to_le_bytes());
    }
    data
}

pub(crate) fn bullet(character: u16) -> Vec<u8> {
    let mut data = vec![0u8; 12];
    data.extend(character.to_le_bytes());
    data
}

pub(crate) fn bin_data(extension: &str, id: u16) -> Vec<u8> {
    let mut data = 1u16.to_le_bytes().to_vec();
    data.extend(id.to_le_bytes());
    data.extend(counted(extension));
    data
}

pub(crate) fn doc_info(shapes: &Shapes) -> Vec<u8> {
    let mut out = record(0x10, 0, &[0u8; 26]);
    out.extend(record(0x11, 0, &[0u8; 72]));
    for (tag, items) in [
        (0x12, &shapes.bin_data),
        (0x15, &shapes.char_shapes),
        (0x17, &shapes.numberings),
        (0x18, &shapes.bullets),
        (0x19, &shapes.para_shapes),
        (0x1A, &shapes.styles),
    ] {
        for item in items {
            out.extend(record(tag, 1, item));
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Para {
    pub(crate) para_shape: u16,
    pub(crate) style: u8,
    pub(crate) divide: u8,
    pub(crate) first_of_page: bool,
    pub(crate) instance: u32,
    units: Vec<u16>,
    runs: Vec<(u32, u32)>,
    controls: Vec<Vec<u8>>,
    lines: Vec<(i32, u32)>,
    line_height: i32,
}

impl Para {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn shape(mut self, para_shape: u16) -> Self {
        self.para_shape = para_shape;
        self
    }

    pub(crate) fn style(mut self, style: u8) -> Self {
        self.style = style;
        self
    }

    pub(crate) fn divide(mut self, divide: u8) -> Self {
        self.divide = divide;
        self
    }

    pub(crate) fn id(mut self, instance: u32) -> Self {
        self.instance = instance;
        self
    }

    pub(crate) fn lines(mut self, lines: &[(i32, u32)]) -> Self {
        self.lines = lines.to_vec();
        self
    }

    pub(crate) fn line_height(mut self, height: i32) -> Self {
        self.line_height = height;
        self
    }

    pub(crate) fn page_start(mut self) -> Self {
        self.first_of_page = true;
        self
    }

    pub(crate) fn text(mut self, text: &str) -> Self {
        self.units.extend(text.encode_utf16());
        self
    }

    pub(crate) fn run(mut self, char_shape: u32) -> Self {
        let at = u32::try_from(self.units.len()).unwrap();
        self.runs.push((at, char_shape));
        self
    }

    pub(crate) fn unit(mut self, unit: u16) -> Self {
        self.units.push(unit);
        self
    }

    pub(crate) fn inline_control(mut self, code: u16) -> Self {
        self.units.push(code);
        self.units.extend([0u16; 6]);
        self.units.push(code);
        self
    }

    pub(crate) fn control(mut self, code: u16, name: &[u8; 4], record: Vec<u8>) -> Self {
        let bytes = id(name);
        self.units.push(code);
        self.units.push(u16::from_le_bytes([bytes[0], bytes[1]]));
        self.units.push(u16::from_le_bytes([bytes[2], bytes[3]]));
        self.units.extend([0u16; 4]);
        self.units.push(code);
        self.controls.push(record);
        self
    }

    pub(crate) fn records(mut self, records: Vec<u8>) -> Self {
        self.controls.push(records);
        self
    }

    pub(crate) fn table(self, table: Vec<u8>) -> Self {
        self.control(11, b"tbl ", table)
    }

    pub(crate) fn drawing(self, object: Vec<u8>) -> Self {
        self.control(11, b"gso ", object)
    }

    pub(crate) fn equation(self, script: &str) -> Self {
        self.control(11, b"eqed", equation(1, script))
    }

    pub(crate) fn footnote(self, paras: &[Para]) -> Self {
        self.control(17, b"fn  ", note(1, b"fn  ", paras))
    }

    pub(crate) fn endnote(self, paras: &[Para]) -> Self {
        self.control(17, b"en  ", note(1, b"en  ", paras))
    }

    pub(crate) fn field(self, name: &[u8; 4], command: &str) -> Self {
        self.control(3, name, field(1, name, command))
    }

    pub(crate) fn number(self, kind: u32, number: u16) -> Self {
        self.control(18, b"atno", auto_number(1, kind, number))
    }

    pub(crate) fn field_end(self) -> Self {
        self.inline_control(4)
    }

    pub(crate) fn bytes(&self, level: u16) -> Vec<u8> {
        let mut units = self.units.clone();
        units.push(13);
        let mut header = Vec::new();
        header.extend((u32::try_from(units.len()).unwrap() | 0x8000_0000).to_le_bytes());
        header.extend([0u8; 4]);
        header.extend(self.para_shape.to_le_bytes());
        header.push(self.style);
        header.push(self.divide);
        header.extend(u16::try_from(self.runs.len().max(1)).unwrap().to_le_bytes());
        header.extend([0u8; 2]);
        header.extend(1u16.to_le_bytes());
        header.extend(self.instance.to_le_bytes());
        let mut out = record(0x42, level, &header);
        let text: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        out.extend(record(0x43, level + 1, &text));
        let runs: Vec<(u32, u32)> = if self.runs.is_empty() {
            vec![(0, 0)]
        } else {
            self.runs.clone()
        };
        let shapes: Vec<u8> = runs
            .iter()
            .flat_map(|(at, shape)| [at.to_le_bytes(), shape.to_le_bytes()].concat())
            .collect();
        out.extend(record(0x44, level + 1, &shapes));
        let segments: Vec<u8> = if self.lines.is_empty() {
            let mut segment = vec![0u8; 36];
            segment[8..12].copy_from_slice(&self.line_height.to_le_bytes());
            if self.first_of_page {
                segment[32] = 1;
            }
            segment
        } else {
            self.lines
                .iter()
                .flat_map(|(vertical, flags)| {
                    let mut segment = vec![0u8; 36];
                    segment[4..8].copy_from_slice(&vertical.to_le_bytes());
                    segment[8..12].copy_from_slice(&self.line_height.to_le_bytes());
                    segment[32..36].copy_from_slice(&flags.to_le_bytes());
                    segment
                })
                .collect()
        };
        out.extend(record(0x45, level + 1, &segments));
        for control in &self.controls {
            out.extend(shift(control, level));
        }
        out
    }
}

pub(crate) fn control_header(level: u16, name: &[u8; 4], after_id: &[u8]) -> Vec<u8> {
    let mut data = id(name).to_vec();
    data.extend(after_id);
    record(0x47, level, &data)
}

pub(crate) fn common(description: &str) -> Vec<u8> {
    let mut data = vec![0u8; 40];
    data.extend(counted(description));
    data
}

pub(crate) fn paragraphs(level: u16, paras: &[Para]) -> Vec<u8> {
    paras.iter().flat_map(|para| para.bytes(level)).collect()
}

pub(crate) fn list_header(level: u16, count: usize, tail: &[u8]) -> Vec<u8> {
    list_header_with(level, count, 0, tail)
}

pub(crate) fn list_header_with(level: u16, count: usize, attributes: u32, tail: &[u8]) -> Vec<u8> {
    let mut data = u32::try_from(count).unwrap().to_le_bytes().to_vec();
    data.extend(attributes.to_le_bytes());
    data.extend(tail);
    record(0x48, level, &data)
}

pub(crate) fn caption(level: u16, direction: u32, paras: &[Para]) -> Vec<u8> {
    let mut tail = direction.to_le_bytes().to_vec();
    tail.extend([0u8; 10]);
    let mut out = list_header(level, paras.len(), &tail);
    out.extend(paragraphs(level, paras));
    out
}

const HEADER_CELL: u32 = 1 << 18;
const OWN_MARGINS: u32 = 1 << 16;

pub(crate) struct Cell {
    pub(crate) row: u16,
    pub(crate) col: u16,
    pub(crate) row_span: u16,
    pub(crate) col_span: u16,
    pub(crate) header: bool,
    pub(crate) height: u32,
    pub(crate) margins: Option<(u16, u16)>,
    pub(crate) paras: Vec<Para>,
}

pub(crate) fn cell(row: u16, col: u16, text: &str) -> Cell {
    Cell {
        row,
        col,
        row_span: 1,
        col_span: 1,
        header: false,
        height: 0,
        margins: None,
        paras: vec![Para::new().text(text)],
    }
}

impl Cell {
    pub(crate) fn span(mut self, row_span: u16, col_span: u16) -> Self {
        self.row_span = row_span;
        self.col_span = col_span;
        self
    }

    pub(crate) fn height(mut self, height: u32) -> Self {
        self.height = height;
        self
    }

    pub(crate) fn header(mut self) -> Self {
        self.header = true;
        self
    }

    pub(crate) fn margins(mut self, top: u16, bottom: u16) -> Self {
        self.margins = Some((top, bottom));
        self
    }

    pub(crate) fn paras(mut self, paras: Vec<Para>) -> Self {
        self.paras = paras;
        self
    }
}

pub(crate) fn table(
    level: u16,
    rows: u16,
    cols: u16,
    cells: &[Cell],
    caption_bytes: &[u8],
) -> Vec<u8> {
    table_placed(level, rows, cols, cells, caption_bytes, 0, 0)
}

const PARAGRAPH_RELATIVE: u32 = 2 << 3;

pub(crate) fn split_table(level: u16, rows: u16, cells: &[Cell], attributes: u32) -> Vec<u8> {
    table_placed(level, rows, 1, cells, &[], PARAGRAPH_RELATIVE, attributes)
}

pub(crate) fn in_line_table(level: u16, cells: &[Cell]) -> Vec<u8> {
    table_placed(level, 1, 1, cells, &[], 1, 0)
}

fn table_placed(
    level: u16,
    rows: u16,
    cols: u16,
    cells: &[Cell],
    caption_bytes: &[u8],
    placement_attributes: u32,
    attributes: u32,
) -> Vec<u8> {
    let mut placement = common("");
    placement[0..4].copy_from_slice(&placement_attributes.to_le_bytes());
    let mut out = control_header(level, b"tbl ", &placement);
    out.extend(caption_bytes);
    let mut data = attributes.to_le_bytes().to_vec();
    data.extend(rows.to_le_bytes());
    data.extend(cols.to_le_bytes());
    out.extend(record(0x4D, level + 1, &data));
    for cell in cells {
        let mut tail = Vec::new();
        tail.extend(cell.col.to_le_bytes());
        tail.extend(cell.row.to_le_bytes());
        tail.extend(cell.col_span.to_le_bytes());
        tail.extend(cell.row_span.to_le_bytes());
        tail.extend(0u32.to_le_bytes());
        tail.extend(cell.height.to_le_bytes());
        let mut attributes = if cell.header { HEADER_CELL } else { 0 };
        if let Some((top, bottom)) = cell.margins {
            attributes |= OWN_MARGINS;
            tail.extend(
                [0u16, 0, top, bottom]
                    .iter()
                    .flat_map(|margin| margin.to_le_bytes()),
            );
        }
        out.extend(list_header_with(
            level + 1,
            cell.paras.len(),
            attributes,
            &tail,
        ));
        out.extend(paragraphs(level + 1, &cell.paras));
    }
    out
}

pub(crate) fn note(level: u16, name: &[u8; 4], paras: &[Para]) -> Vec<u8> {
    let mut out = control_header(level, name, &[0u8; 12]);
    out.extend(list_header(level + 1, paras.len(), &[]));
    out.extend(paragraphs(level + 1, paras));
    out
}

pub(crate) fn field(level: u16, name: &[u8; 4], command: &str) -> Vec<u8> {
    field_with(level, name, 0, command)
}

pub(crate) fn field_with(level: u16, name: &[u8; 4], attributes: u32, command: &str) -> Vec<u8> {
    let mut tail = attributes.to_le_bytes().to_vec();
    tail.push(0);
    tail.extend(counted(command));
    tail.extend([0u8; 4]);
    control_header(level, name, &tail)
}

pub(crate) fn auto_number(level: u16, kind: u32, number: u16) -> Vec<u8> {
    let mut tail = kind.to_le_bytes().to_vec();
    tail.extend(number.to_le_bytes());
    tail.extend([0u8; 6]);
    control_header(level, b"atno", &tail)
}

pub(crate) fn bookmark(level: u16, name: &str) -> Vec<u8> {
    let mut out = control_header(level, b"bokm", &[]);
    out.extend(bookmark_name(level, name));
    out
}

pub(crate) fn bookmark_field(level: u16, name: &str) -> Vec<u8> {
    let mut out = field(level, b"%bmk", "");
    out.extend(bookmark_name(level, name));
    out
}

fn bookmark_name(level: u16, name: &str) -> Vec<u8> {
    let mut data = 0x021Bu16.to_le_bytes().to_vec();
    data.extend(1u16.to_le_bytes());
    data.extend([0u8; 2]);
    data.extend(0x4000u16.to_le_bytes());
    data.extend(1u16.to_le_bytes());
    data.extend(counted(name));
    record(0x57, level + 1, &data)
}

pub(crate) fn form(level: u16, kind: &[u8; 4], properties: &str) -> Vec<u8> {
    let mut out = control_header(level, b"form", &common(""));
    let mut data = id(kind).to_vec();
    data.extend([0u8; 8]);
    data.extend(counted(properties));
    out.extend(record(0x5B, level + 1, &data));
    out
}

pub(crate) fn equation(level: u16, script: &str) -> Vec<u8> {
    let mut out = control_header(level, b"eqed", &common(""));
    let mut data = vec![0u8; 4];
    data.extend(counted(script));
    out.extend(record(0x58, level + 1, &data));
    out
}

pub(crate) fn ruby(level: u16, main: &str, sub: &str) -> Vec<u8> {
    let mut tail = counted(main);
    tail.extend(counted(sub));
    tail.extend([0u8; 16]);
    tail.extend(3u32.to_le_bytes());
    control_header(level, b"tdut", &tail)
}

pub(crate) fn overlap(level: u16, characters: &str, border: u8) -> Vec<u8> {
    let mut tail = counted(characters);
    tail.extend([border, 0xFD, 0, 0]);
    control_header(level, b"tcps", &tail)
}

pub(crate) fn section_definition(level: u16, outline: u16, page_start: u16) -> Vec<u8> {
    let mut tail = vec![0u8; 14];
    tail.extend(outline.to_le_bytes());
    tail.extend(page_start.to_le_bytes());
    tail.extend([0u8; 12]);
    control_header(level, b"secd", &tail)
}

pub(crate) fn section_with_page(level: u16, top: u32, header: u32) -> Vec<u8> {
    section_with_paper(level, 0, top, header)
}

pub(crate) fn section_with_paper(level: u16, height: u32, top: u32, header: u32) -> Vec<u8> {
    let mut out = control_header(level, b"secd", &[0u8; 30]);
    let mut page = vec![0u8; 40];
    page[4..8].copy_from_slice(&height.to_le_bytes());
    page[16..20].copy_from_slice(&top.to_le_bytes());
    page[24..28].copy_from_slice(&header.to_le_bytes());
    out.extend(record(0x49, level + 1, &page));
    out
}

pub(crate) fn section_with_master_pages(level: u16, attributes: u32, lists: &[&[Para]]) -> Vec<u8> {
    let mut tail = attributes.to_le_bytes().to_vec();
    tail.extend([0u8; 26]);
    let mut out = control_header(level, b"secd", &tail);
    for paras in lists {
        out.extend(list_header(level + 1, paras.len(), &[0u8; 20]));
        out.extend(paragraphs(level + 1, paras));
    }
    out
}

pub(crate) fn section_with_note_marks(level: u16, marks: [(char, char); 2]) -> Vec<u8> {
    let mut out = control_header(level, b"secd", &[0u8; 30]);
    for (prefix, suffix) in marks {
        let mut shape = vec![0u8; 6];
        for c in [prefix, suffix] {
            shape.extend(u16::try_from(u32::from(c)).unwrap_or(0).to_le_bytes());
        }
        shape.extend([0u8; 16]);
        out.extend(record(0x4A, level + 1, &shape));
    }
    out
}

pub(crate) fn column_definition(level: u16, count: u16) -> Vec<u8> {
    let mut tail = (count << 2).to_le_bytes().to_vec();
    tail.extend([0u8; 10]);
    control_header(level, b"cold", &tail)
}

pub(crate) fn extended_master_page(level: u16, kind: u16, paras: &[Para]) -> Vec<u8> {
    let mut tail = vec![0u8; 20];
    tail[0..4].copy_from_slice(&66_612u32.to_le_bytes());
    tail[4..8].copy_from_slice(&90_846u32.to_le_bytes());
    tail[10..12].copy_from_slice(&kind.to_le_bytes());
    let mut out = list_header(level, paras.len(), &tail);
    out.extend(paragraphs(level, paras));
    out
}

pub(crate) fn picture(
    level: u16,
    description: &str,
    bin_item: u16,
    caption_bytes: &[u8],
) -> Vec<u8> {
    let mut out = control_header(level, b"gso ", &common(description));
    out.extend(caption_bytes);
    out.extend(picture_component(level + 1, bin_item));
    out
}

pub(crate) fn ole(level: u16, bin_item: u16) -> Vec<u8> {
    let mut out = control_header(level, b"gso ", &common(""));
    out.extend(record(0x4C, level + 1, &id(b"$ole")));
    let mut data = vec![0u8; 12];
    data.extend(bin_item.to_le_bytes());
    data.extend([0u8; 16]);
    out.extend(record(0x54, level + 2, &data));
    out
}

pub(crate) fn text_art(level: u16, text: &str) -> Vec<u8> {
    let mut out = control_header(level, b"gso ", &common(""));
    out.extend(record(0x4C, level + 1, &id(b"$tat")));
    let mut data = vec![0u8; 32];
    let units: Vec<u16> = text.encode_utf16().collect();
    data.extend(u16::try_from(units.len()).unwrap().to_le_bytes());
    data.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    data.extend([0u8; 2]);
    out.extend(record(0x5A, level + 2, &data));
    out
}

pub(crate) fn storage_data(id: u16) -> Vec<u8> {
    let mut data = 2u16.to_le_bytes().to_vec();
    data.extend(id.to_le_bytes());
    data.extend(counted("OLE"));
    data
}

pub(crate) fn text_box(level: u16, paras: &[Para]) -> Vec<u8> {
    text_box_placed(level, paras, false, &[])
}

pub(crate) fn in_line_text_box(level: u16, paras: &[Para]) -> Vec<u8> {
    text_box_placed(level, paras, true, &[])
}

pub(crate) fn captioned_in_line_text_box(
    level: u16,
    paras: &[Para],
    caption_bytes: &[u8],
) -> Vec<u8> {
    text_box_placed(level, paras, true, caption_bytes)
}

pub(crate) fn floating_text_box(
    level: u16,
    paras: &[Para],
    edge: u32,
    offset: i32,
    height: i32,
) -> Vec<u8> {
    let mut placement = common("");
    placement[0..4].copy_from_slice(&(edge << 3).to_le_bytes());
    placement[4..8].copy_from_slice(&offset.to_le_bytes());
    placement[16..20].copy_from_slice(&height.to_le_bytes());
    text_box_with(level, paras, placement, &[])
}

fn text_box_placed(level: u16, paras: &[Para], in_line: bool, caption_bytes: &[u8]) -> Vec<u8> {
    let mut placement = common("");
    placement[0] = u8::from(in_line);
    text_box_with(level, paras, placement, caption_bytes)
}

fn text_box_with(level: u16, paras: &[Para], placement: Vec<u8>, caption_bytes: &[u8]) -> Vec<u8> {
    let mut out = control_header(level, b"gso ", &placement);
    out.extend(caption_bytes);
    out.extend(rectangle_component(level + 1, paras));
    out.extend(record(0x4F, level + 2, &[0u8; 33]));
    out
}

pub(crate) fn group(level: u16, children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = control_header(level, b"gso ", &common(""));
    out.extend(record(0x4C, level + 1, &id(b"$con")));
    for child in children {
        out.extend(child);
    }
    out
}

pub(crate) fn picture_component(level: u16, bin_item: u16) -> Vec<u8> {
    let mut out = record(0x4C, level, &id(b"$pic"));
    let mut data = vec![0u8; 71];
    data.extend(bin_item.to_le_bytes());
    data.extend([0u8; 8]);
    out.extend(record(0x55, level + 1, &data));
    out
}

pub(crate) fn rectangle_component(level: u16, paras: &[Para]) -> Vec<u8> {
    let mut out = record(0x4C, level, &id(b"$rec"));
    out.extend(list_header(level + 1, paras.len(), &[]));
    out.extend(paragraphs(level + 1, paras));
    out
}

pub(crate) fn file_header(attributes: u32) -> Vec<u8> {
    let mut data = vec![0u8; 256];
    data[..17].copy_from_slice(b"HWP Document File");
    data[32..36].copy_from_slice(&0x0500_0304u32.to_le_bytes());
    data[36..40].copy_from_slice(&attributes.to_le_bytes());
    data
}

pub(crate) fn compress(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(data, 6)
}

pub(crate) const FLAG_DISTRIBUTION: u32 = 1 << 2;

pub(crate) const DISTRIBUTION_KEY: [u8; 16] = *b"fixture key 0123";

pub(crate) fn hwp_with(attributes: u32, info: &[u8], sections: &[Vec<u8>]) -> Vec<u8> {
    hwp_with_streams(attributes, info, sections, &[])
}

pub(crate) fn hwp_with_streams(
    attributes: u32,
    info: &[u8],
    sections: &[Vec<u8>],
    extra: &[(&str, &[u8])],
) -> Vec<u8> {
    let pack = |data: &[u8]| {
        if attributes & FLAG_COMPRESSED != 0 {
            compress(data)
        } else {
            data.to_vec()
        }
    };
    let header = file_header(attributes);
    let info = pack(info);
    let bodies: Vec<Vec<u8>> = sections
        .iter()
        .enumerate()
        .map(|(index, section)| {
            let body = pack(section);
            if attributes & FLAG_DISTRIBUTION != 0 {
                view_stream(0x0102_0300 | index as u32, &DISTRIBUTION_KEY, &body)
            } else {
                body
            }
        })
        .collect();
    let storage = if attributes & FLAG_DISTRIBUTION != 0 {
        "ViewText"
    } else {
        "BodyText"
    };
    let names: Vec<String> = (0..bodies.len())
        .map(|index| format!("{storage}/Section{index}"))
        .collect();
    let mut streams: Vec<(&str, &[u8])> = vec![("FileHeader", &header), ("DocInfo", &info)];
    for (name, body) in names.iter().zip(&bodies) {
        streams.push((name, body));
    }
    streams.extend_from_slice(extra);
    compound_streams(&streams)
}

pub(crate) fn hwp(shapes: &Shapes, sections: &[Vec<u8>]) -> Vec<u8> {
    hwp_with(0, &doc_info(shapes), sections)
}

impl Shapes {
    pub(crate) fn plain() -> Self {
        Self {
            char_shapes: vec![char_shape(0)],
            para_shapes: vec![para_shape(0, 0, 0)],
            styles: vec![style("\u{BC14}\u{D0D5}\u{AE00}", "Normal", 0, 0)],
            ..Self::default()
        }
    }
}

pub(crate) fn markdown(shapes: &Shapes, paras: &[Para]) -> String {
    crate::to_markdown(&hwp(shapes, &[paragraphs(0, paras)])).unwrap()
}

fn sbox() -> [u8; 256] {
    let multiply = |mut a: u8, mut b: u8| {
        let mut product = 0u8;
        while b != 0 {
            if b & 1 != 0 {
                product ^= a;
            }
            let carry = a & 0x80;
            a <<= 1;
            if carry != 0 {
                a ^= 0x1B;
            }
            b >>= 1;
        }
        product
    };
    let mut table = [0u8; 256];
    for (x, slot) in table.iter_mut().enumerate() {
        let mut inverse = 0u8;
        for candidate in 1..=255u8 {
            if multiply(x as u8, candidate) == 1 {
                inverse = candidate;
            }
        }
        *slot = inverse
            ^ inverse.rotate_left(1)
            ^ inverse.rotate_left(2)
            ^ inverse.rotate_left(3)
            ^ inverse.rotate_left(4)
            ^ 0x63;
    }
    table
}

fn times_two(byte: u8) -> u8 {
    (byte << 1) ^ if byte & 0x80 != 0 { 0x1B } else { 0 }
}

pub(crate) fn aes_encrypt_ecb(key: &[u8; 16], data: &[u8]) -> Vec<u8> {
    assert_eq!(data.len() % 16, 0);
    let sbox = sbox();
    let mut words: Vec<[u8; 4]> = key.chunks(4).map(|word| word.try_into().unwrap()).collect();
    let mut constant = 1u8;
    for at in 4..44 {
        let mut word = words[at - 1];
        if at % 4 == 0 {
            word.rotate_left(1);
            word = word.map(|byte| sbox[usize::from(byte)]);
            word[0] ^= constant;
            constant = times_two(constant);
        }
        let earlier = words[at - 4];
        words.push(std::array::from_fn(|n| word[n] ^ earlier[n]));
    }
    let round_key = |round: usize| -> Vec<u8> { words[round * 4..round * 4 + 4].concat() };
    let mut out = Vec::new();
    for block in data.chunks(16) {
        let mut state: Vec<u8> = block.to_vec();
        let xor_key = |state: &mut Vec<u8>, round: usize| {
            for (byte, key_byte) in state.iter_mut().zip(round_key(round)) {
                *byte ^= key_byte;
            }
        };
        xor_key(&mut state, 0);
        for round in 1..=10 {
            let substituted: Vec<u8> = state.iter().map(|byte| sbox[usize::from(*byte)]).collect();
            let mut shifted = vec![0u8; 16];
            for column in 0..4 {
                for row in 0..4 {
                    shifted[column * 4 + row] = substituted[((column + row) % 4) * 4 + row];
                }
            }
            state = shifted;
            if round != 10 {
                for column in state.chunks_mut(4) {
                    let [a, b, c, d]: [u8; 4] = column.try_into().unwrap();
                    let (a2, b2, c2, d2) = (times_two(a), times_two(b), times_two(c), times_two(d));
                    column[0] = a2 ^ b2 ^ b ^ c ^ d;
                    column[1] = a ^ b2 ^ c2 ^ c ^ d;
                    column[2] = a ^ b ^ c2 ^ d2 ^ d;
                    column[3] = a2 ^ a ^ b ^ c ^ d2;
                }
            }
            xor_key(&mut state, round);
        }
        out.extend(state);
    }
    out
}

pub(crate) fn pad_stream(seed: u32) -> Vec<u8> {
    let mut state = seed;
    let mut next = move || {
        state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
        (state >> 16) & 0x7FFF
    };
    let mut pad = Vec::new();
    while pad.len() < 256 {
        let value = (next() & 0xFF) as u8;
        let count = (next() & 0x0F) + 1;
        pad.extend(std::iter::repeat_n(value, count as usize));
    }
    pad.truncate(256);
    pad
}

pub(crate) fn distribution_record(seed: u32, key: &[u8; 16]) -> Vec<u8> {
    let pad = pad_stream(seed);
    let mut plain = vec![0u8; 256];
    plain[..4].copy_from_slice(&seed.to_le_bytes());
    for (byte, mask) in plain.iter_mut().zip(&pad).take(4) {
        *byte ^= mask;
    }
    let offset = (seed & 0x0F) as usize + 4;
    plain[offset..offset + 16].copy_from_slice(key);
    plain
        .iter()
        .zip(pad)
        .map(|(byte, mask)| byte ^ mask)
        .collect()
}

pub(crate) fn view_stream(seed: u32, key: &[u8; 16], body: &[u8]) -> Vec<u8> {
    let mut stream = record(28, 0, &distribution_record(seed, key));
    let missing = 16 - body.len() % 16;
    let mut padded = body.to_vec();
    padded.extend(std::iter::repeat_n(missing as u8, missing));
    stream.extend(aes_encrypt_ecb(key, &padded));
    stream
}

pub(crate) enum SheetCell {
    Empty,
    Text(&'static str),
    Number(f64),
}

pub(crate) fn vt_chart(rows: &[&[SheetCell]]) -> Vec<u8> {
    let mut classes: Vec<&str> = Vec::new();
    let mut out = vec![0u8; 40];
    let mut class = |out: &mut Vec<u8>, name: &'static str| {
        if let Some(index) = classes.iter().position(|known| *known == name) {
            out.extend(u32::try_from(index).unwrap().to_le_bytes());
            return;
        }
        out.extend(u32::try_from(classes.len()).unwrap().to_le_bytes());
        out.extend(u16::try_from(name.len() + 1).unwrap().to_le_bytes());
        out.extend(name.as_bytes());
        out.extend([0, 1, 0]);
        classes.push(name);
    };
    class(&mut out, "VtChart");
    out.extend(1u32.to_le_bytes());
    class(&mut out, "VtDataGrid");
    class(&mut out, "VtMatrix");
    class(&mut out, "VtCollection");
    out.extend(0u16.to_le_bytes());
    class(&mut out, "VtObject");
    out.extend(u16::try_from(rows.len()).unwrap().to_le_bytes());
    out.extend(u16::try_from(rows[0].len()).unwrap().to_le_bytes());
    for (sequence, cell) in rows.iter().flat_map(|row| row.iter()).enumerate() {
        let sequence = u32::try_from(sequence + 1).unwrap();
        match cell {
            SheetCell::Empty => {
                out.extend(u32::MAX.to_le_bytes());
                continue;
            }
            SheetCell::Text(text) => {
                out.extend(sequence.to_le_bytes());
                class(&mut out, "VtString");
                let mut field = vec![b'?'; text.chars().count()];
                field.extend([0, 0]);
                field.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
                out.extend(u16::try_from(field.len()).unwrap().to_le_bytes());
                out.extend(field);
                out.push(0x6B);
            }
            SheetCell::Number(value) => {
                out.extend(sequence.to_le_bytes());
                class(&mut out, "VtDouble");
                out.extend(value.to_le_bytes());
                out.extend(u16::MAX.to_le_bytes());
            }
        }
        class(&mut out, "VtValue");
        class(&mut out, "VtObject");
    }
    out
}
