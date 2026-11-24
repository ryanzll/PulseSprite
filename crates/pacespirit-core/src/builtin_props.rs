use crate::bindings::PropDriver;
use crate::compositor::{scale_nearest, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BuiltinPropInfo {
    pub id: String,
    pub label: String,
    pub default_driver: PropDriver,
}

pub fn builtin_prop_catalog() -> Vec<BuiltinPropInfo> {
    vec![
        BuiltinPropInfo {
            id: "builtin:none".to_string(),
            label: "无道具".to_string(),
            default_driver: PropDriver::None,
        },
        BuiltinPropInfo {
            id: "builtin:mem_bar".to_string(),
            label: "内存条 (RAM)".to_string(),
            default_driver: PropDriver::Level,
        },
        BuiltinPropInfo {
            id: "builtin:windmill".to_string(),
            label: "旋转风车".to_string(),
            default_driver: PropDriver::Rate,
        },
        BuiltinPropInfo {
            id: "builtin:thermometer".to_string(),
            label: "温度计".to_string(),
            default_driver: PropDriver::Level,
        },
        BuiltinPropInfo {
            id: "builtin:battery".to_string(),
            label: "电池格".to_string(),
            default_driver: PropDriver::Level,
        },
        BuiltinPropInfo {
            id: "builtin:bolt".to_string(),
            label: "高压闪电".to_string(),
            default_driver: PropDriver::Rate,
        },
        BuiltinPropInfo {
            id: "builtin:disk".to_string(),
            label: "磁盘读写灯".to_string(),
            default_driver: PropDriver::Rate,
        },
        BuiltinPropInfo {
            id: "builtin:alert".to_string(),
            label: "三角告警标".to_string(),
            default_driver: PropDriver::Level,
        },
    ]
}

fn draw_pattern(
    pattern: &[&str],
    colors: &HashMap<char, [u8; 4]>,
    offset_x: u32,
    offset_y: u32,
) -> RgbaImage {
    let mut img = RgbaImage::new_transparent(16, 16);
    for (dy, row) in pattern.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            if ch != '.' {
                if let Some(&rgba) = colors.get(&ch) {
                    img.set_pixel(offset_x + dx as u32, offset_y + dy as u32, rgba);
                }
            }
        }
    }
    img
}

fn make_palette(entries: &[(char, [u8; 4])]) -> HashMap<char, [u8; 4]> {
    entries.iter().copied().collect()
}

pub fn render_builtin_prop_frames(id: &str, size: u32) -> Option<Vec<RgbaImage>> {
    let outline = [16, 18, 28, 255];
    let white = [255, 255, 255, 255];
    let fan_blue = [38, 160, 255, 255];
    let fan_yellow = [255, 222, 48, 255];
    let temp_red = [255, 48, 48, 255];
    let temp_hi = [255, 196, 196, 255];
    let pcb_green = [36, 198, 84, 255];
    let dram_dark = [34, 38, 48, 255];
    let gold = [255, 206, 28, 255];
    let amber = [255, 164, 36, 255];
    let cyan = [56, 224, 240, 255];
    let drive_gray = [178, 190, 210, 255];
    let drive_dark = [68, 78, 96, 255];

    let frames_16 = match id {
        "builtin:none" | "none" => return Some(Vec::new()),
        "builtin:windmill" => {
            let pal = make_palette(&[
                ('O', outline),
                ('B', fan_blue),
                ('W', white),
                ('Y', fan_yellow),
            ]);
            let f1 = draw_pattern(
                &[
                    "...OOOO...",
                    "...OWBO...",
                    "...OWBO...",
                    "OOOOWBOOOO",
                    "OBBBYYWWWO",
                    "OWWWYYBBBO",
                    "OOOOBWOOOO",
                    "...OBWO...",
                    "...OBWO...",
                    "...OOOO...",
                ],
                &pal,
                6,
                6,
            );
            let f2 = draw_pattern(
                &[
                    ".OO....OO.",
                    "OWBO..OWWO",
                    "OWWBOOWBWO",
                    ".OWBBWWBO.",
                    "..OWYYBO..",
                    "..OBYYWO..",
                    ".OBWWBBWO.",
                    "OWBWOOBWWO",
                    "OWWO..OBWO",
                    ".OO....OO.",
                ],
                &pal,
                6,
                6,
            );
            vec![f1, f2]
        }
        "builtin:thermometer" => {
            let pal = make_palette(&[
                ('O', outline),
                ('W', white),
                ('R', temp_red),
                ('H', temp_hi),
            ]);
            vec![draw_pattern(
                &[
                    "..OOO..",
                    ".OWWWO.",
                    ".OWRWO.",
                    ".OWRWO.",
                    ".OWRWO.",
                    ".OWRWO.",
                    ".OWRWO.",
                    "OORRROO",
                    "ORRRRRO",
                    "ORHRRRO",
                    "ORRRRRO",
                    ".ORRRO.",
                    "..OOO..",
                ],
                &pal,
                9,
                3,
            )]
        }
        "builtin:mem_bar" => {
            let pal = make_palette(&[
                ('O', outline),
                ('G', pcb_green),
                ('C', dram_dark),
                ('Y', gold),
            ]);
            vec![draw_pattern(
                &[
                    "OOOOOOOOOOOO",
                    "OGGGGGGGGGGO",
                    "OGCCGCCGCCGO",
                    "OGCCGCCGCCGO",
                    "OGGGGGGGGGGO",
                    "OYYYYOOYYYYO",
                    "OYOYO..OYOYO",
                    ".O.O....O.O.",
                ],
                &pal,
                4,
                8,
            )]
        }
        "builtin:battery" => {
            let pal = make_palette(&[
                ('O', outline),
                ('W', white),
                ('G', pcb_green),
                ('A', amber),
            ]);
            let f1 = draw_pattern(
                &[
                    "OOOOOOOOO.",
                    "OGGGWGGGOO",
                    "OGGGWGGGGO",
                    "OGGGWGGGGO",
                    "OGGGWGGGGO",
                    "OGGGWGGGOO",
                    "OOOOOOOOO.",
                ],
                &pal,
                5,
                8,
            );
            let f2 = draw_pattern(
                &[
                    "OOOOOOOOO.",
                    "OAAAWGGGOO",
                    "OAAAWGGGGO",
                    "OAAAWGGGGO",
                    "OAAAWGGGGO",
                    "OAAAWGGGOO",
                    "OOOOOOOOO.",
                ],
                &pal,
                5,
                8,
            );
            vec![f1, f2]
        }
        "builtin:bolt" => {
            let pal = make_palette(&[
                ('O', outline),
                ('Y', fan_yellow),
                ('W', white),
                ('A', amber),
            ]);
            let f1 = draw_pattern(
                &[
                    "....OOOO.",
                    "...OYYYO.",
                    "..OYYWYO.",
                    ".OYYWYO..",
                    "OYYWOOOO.",
                    "OYYYYYYYO",
                    ".OOOOYYYO",
                    "...OYYYO.",
                    "..OYYYO..",
                    "..OYYO...",
                    "..OOO....",
                ],
                &pal,
                6,
                4,
            );
            let f2 = draw_pattern(
                &[
                    "....OOOO.",
                    "...OWWWO.",
                    "..OWWWYO.",
                    ".OWWYYO..",
                    "OWYYOOOO.",
                    "OWWWYYYYO",
                    ".OOOOWYYO",
                    "...OWYYO.",
                    "..OAYYO..",
                    "..OAYO...",
                    "..OOO....",
                ],
                &pal,
                6,
                4,
            );
            vec![f1, f2]
        }
        "builtin:disk" => {
            let pal = make_palette(&[
                ('O', outline),
                ('L', drive_gray),
                ('D', drive_dark),
                ('G', pcb_green),
                ('C', cyan),
                ('W', white),
            ]);
            let f1 = draw_pattern(
                &[
                    ".OOOOOOOO.",
                    "OLLLLLLLLO",
                    "OLDDDDDDLO",
                    "OLDDDDDDLO",
                    "OLLLLLLLLO",
                    "ODDDDDDDDO",
                    "ODGGWDDDDO",
                    "ODDDDDDDDO",
                    ".OOOOOOOO.",
                ],
                &pal,
                5,
                6,
            );
            let f2 = draw_pattern(
                &[
                    ".OOOOOOOO.",
                    "OLLLLLLLLO",
                    "OLDDDDDDLO",
                    "OLDDDDDDLO",
                    "OLLLLLLLLO",
                    "ODDDDDDDDO",
                    "ODCCWDDDDO",
                    "ODDDDDDDDO",
                    ".OOOOOOOO.",
                ],
                &pal,
                5,
                6,
            );
            vec![f1, f2]
        }
        "builtin:alert" => {
            let pal = make_palette(&[
                ('O', outline),
                ('Y', fan_yellow),
                ('R', temp_red),
                ('W', white),
            ]);
            let f1 = draw_pattern(
                &[
                    "...OOO...",
                    "..OYYYO..",
                    "..OYOYO..",
                    ".OYYOYYO.",
                    ".OYYOYYO.",
                    "OYYYOYYYO",
                    "OYYYYYYYO",
                    "OYYYOYYYO",
                    "OYYYYYYYO",
                    ".OOOOOOO.",
                ],
                &pal,
                6,
                5,
            );
            let f2 = draw_pattern(
                &[
                    "...OOO...",
                    "..ORRRO..",
                    "..ORWRO..",
                    ".ORRWWRRO",
                    ".ORRWWRRO",
                    "ORRRWRRRO",
                    "ORRRRRRRO",
                    "ORRRWRRRO",
                    "ORRRRRRRO",
                    ".OOOOOOO.",
                ],
                &pal,
                6,
                5,
            );
            vec![f1, f2]
        }
        _ => return None,
    };

    if size == 16 {
        Some(frames_16)
    } else {
        Some(
            frames_16
                .into_iter()
                .map(|img| scale_nearest(&img, size))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_props_strictly_respect_p7_safe_area() {
        for info in builtin_prop_catalog() {
            let frames = render_builtin_prop_frames(&info.id, 16)
                .unwrap_or_else(|| panic!("missing builtin prop {}", info.id));
            if info.id == "builtin:none" {
                assert!(frames.is_empty());
                continue;
            }
            assert!(!frames.is_empty(), "{} has 0 frames", info.id);
            for (idx, frame) in frames.iter().enumerate() {
                assert_eq!(frame.width, 16);
                assert_eq!(frame.height, 16);
                let mut opaque = 0usize;
                for y in 0..16 {
                    for x in 0..16 {
                        let px = frame.get_pixel(x, y);
                        if px[3] > 0 {
                            opaque += 1;
                            assert!(
                                (4..=15).contains(&x) && (3..=15).contains(&y),
                                "prop {} frame {} pixel ({}, {}) out of P7 safe area x:4..15, y:3..15",
                                info.id,
                                idx,
                                x,
                                y
                            );
                        }
                    }
                }
                assert!(opaque > 0, "prop {} frame {} is completely transparent", info.id, idx);
            }
        }
    }
}
