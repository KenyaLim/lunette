use crate::config::Config;
pub fn css(c: &Config) -> String {
    format!(
        r#"
#lunette {{
 background-color: {bg};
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
#lunette #media {{
 background-color: alpha({fg}, 0.07);
 padding: 8px;
 border-radius: 12px;
}}
"#,
        bg = c.s("background"),
        fg = c.s("foreground"),
        pink = c.s("accent"),
        blue = c.s("secondary"),
        font = c.n("font_size"),
        radius = c.n("radius")
    )
}
