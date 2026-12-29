//! 컬러 이모지. fontdue는 윤곽선만 그리는데 이모지 폰트에는 그림이 들어 있어서,
//! 이모지만 OS에 그려 달라고 한다.

/// `width`×`height` 칸에 맞춰 그린 RGBA 그림(알파를 미리 곱하지 않은 값).
/// 컬러 폰트에 `c`가 없으면 None.
#[cfg(target_os = "macos")]
pub fn rasterize(c: char, width: u32, height: u32) -> Option<Vec<u8>> {
    use core_graphics::base::kCGImageAlphaPremultipliedLast;
    use core_graphics::color_space::CGColorSpace;
    use core_graphics::context::CGContext;
    use core_graphics::geometry::CGPoint;
    use core_text::font as ct_font;
    use core_text::font_descriptor::kCTFontDefaultOrientation;

    if width == 0 || height == 0 {
        return None;
    }
    // 100pt에서 크기를 재고, 칸에 들어가는 가장 큰 크기로 다시 만든다.
    const PROBE: f64 = 100.0;
    let font = ct_font::new_from_name("Apple Color Emoji", PROBE).ok()?;
    let mut utf16 = [0u16; 2];
    let len = c.encode_utf16(&mut utf16).len();
    let mut glyphs = [0u16; 2];
    let found = unsafe {
        font.get_glyphs_for_characters(utf16.as_ptr(), glyphs.as_mut_ptr(), len as isize)
    };
    if !found || glyphs[0] == 0 {
        return None;
    }
    let glyph = [glyphs[0]];
    let probe = font.get_bounding_rects_for_glyphs(kCTFontDefaultOrientation, &glyph);
    if probe.size.width <= 0.0 || probe.size.height <= 0.0 {
        return None;
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let scale = (w / probe.size.width).min(h / probe.size.height);
    let font = font.clone_with_font_size(PROBE * scale);
    let bounds = font.get_bounding_rects_for_glyphs(kCTFontDefaultOrientation, &glyph);
    let origin = CGPoint::new(
        (w - bounds.size.width) / 2.0 - bounds.origin.x,
        (h - bounds.size.height) / 2.0 - bounds.origin.y,
    );

    let mut context = CGContext::create_bitmap_context(
        None,
        width as usize,
        height as usize,
        8,
        width as usize * 4,
        &CGColorSpace::create_device_rgb(),
        kCGImageAlphaPremultipliedLast,
    );
    font.draw_glyphs(&glyph, &[origin], context.clone());
    context.flush();

    let mut rgba = context.data().to_vec();
    // 렌더러는 알파를 곱하지 않은 색을 섞는다.
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 {
            for channel in &mut pixel[..3] {
                *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }
    Some(rgba)
}

#[cfg(not(target_os = "macos"))]
pub fn rasterize(_c: char, _width: u32, _height: u32) -> Option<Vec<u8>> {
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// 불투명한 픽셀들의 평균색.
    fn average(rgba: &[u8]) -> [u32; 3] {
        let solid: Vec<_> = rgba.chunks_exact(4).filter(|p| p[3] > 200).collect();
        assert!(!solid.is_empty(), "nothing drawn");
        [0, 1, 2].map(|i| solid.iter().map(|p| u32::from(p[i])).sum::<u32>() / solid.len() as u32)
    }

    #[test]
    fn emoji_keep_their_own_colours() {
        let [r, g, b] = average(&rasterize('🍅', 40, 40).unwrap());
        assert!(r > g + 50 && r > b + 50, "tomato is {r},{g},{b}");
        let [r, g, b] = average(&rasterize('✅', 40, 40).unwrap());
        assert!(g > r && g > b, "check mark is {r},{g},{b}");
    }

    #[test]
    fn emoji_fill_the_box_the_right_way_up() {
        let (w, h) = (40, 44);
        let rgba = rasterize('🍅', w, h).unwrap();
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        let inked = |row: u32| (0..w).any(|x| rgba[((row * w + x) * 4 + 3) as usize] > 0);
        let rows = (0..h).filter(|&y| inked(y)).count() as u32;
        assert!(rows >= w * 8 / 10, "only {rows} rows of {h} are drawn");
        // 토마토 꼭지는 초록이고 위쪽에 있다.
        let green = |rows: std::ops::Range<u32>| {
            rows.flat_map(|y| (0..w).map(move |x| ((y * w + x) * 4) as usize))
                .filter(|&i| rgba[i + 3] > 200 && rgba[i + 1] > rgba[i])
                .count()
        };
        assert!(green(0..h / 2) > green(h / 2..h), "drawn upside down");
    }

    #[test]
    fn characters_without_a_colour_glyph_are_left_alone() {
        assert!(rasterize('한', 40, 40).is_none());
    }
}
