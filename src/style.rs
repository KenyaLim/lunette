use crate::config::Config;
pub fn css(c: &Config) -> String {
    let same = c.s("background").eq_ignore_ascii_case(c.s("foreground"));
    let rgb = u32::from_str_radix(&c.s("background")[1..], 16).unwrap();
    let light = 299 * (rgb >> 16) + 587 * ((rgb >> 8) & 255) + 114 * (rgb & 255) > 140000;
    let (fg, accent, secondary) = if same && light {
        ("#201B28", "#502446", "#203958")
    } else if same {
        ("#F9EDF5", "#F4B8D7", "#A9CBF9")
    } else {
        (c.s("foreground"), c.s("accent"), c.s("secondary"))
    };
    format!(
        r#"
#lunette {{
 background-color: alpha({bg}, {alpha});
 border-radius: {radius}px;
}}
#lunette label, #lunette button {{
 color: {fg};
 font-size: {font}px;
}}
#lunette button {{
 background: transparent;
 border: none;
 box-shadow: none;
 text-shadow: none;
 padding: 3px 7px;
 min-width: 16px;
 min-height: 18px;
 border-radius: 12px;
}}
#lunette button:hover {{ background: alpha({blue}, 0.16); }}
#lunette #toggle label {{ color: {pink}; font-weight: bold; }}
#lunette #system, #lunette #clock {{ color: {blue}; }}
#lunette #media, #lunette #calendar {{
 background-color: alpha({fg}, 0.07);
 padding: 8px;
 border-radius: 12px;
}}
#lunette #calendar viewport, #lunette #calendar scrolledwindow {{background:transparent; border:none;}}
#lunette #calendar button {{padding: 3px 5px;}}
#lunette #selected-day {{background: {pink};}}
#lunette #selected-day label {{color:{bg};font-weight:bold;}}
#lunette #toggle #now-playing {{color:{fg};font-weight:normal;}}
#lunette #artist, #lunette #system, #lunette #day label {{font-size:{small}px;color:{blue};}}
#lunette #song {{font-weight:bold;}}
#lunette button image {{color:{fg};}}
#lunette #media button:nth-child(3) {{background:alpha({pink},0.23);}}
"#,
        small = (c.n("font_size") - 1).max(10),
        alpha = c.n("background_opacity") as f64 / 100.,
        bg = c.s("background"),
        fg = fg,
        pink = accent,
        blue = secondary,
        font = c.n("font_size"),
        radius = c.n("radius")
    )
}
